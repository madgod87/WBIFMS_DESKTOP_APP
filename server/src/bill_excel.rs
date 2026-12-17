use crate::access_import::{infer_fy, parse_access_date, parse_csv_records};
use crate::db::create_bill;
use crate::models::{
    BatchBillImportSummary, BeneficiaryInput, CreateBillRequest, ParsedAllotmentRow,
    PdfParsePreview,
};
use crate::pdf_parser::sanitize_hoa;
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use chrono::{Duration, NaiveDate};
use rusqlite::Connection;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Cursor;

fn norm_col(s: &str) -> String {
    s.trim_start_matches('\u{feff}')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn cell_to_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if (f - f.round()).abs() < 1e-6 && f.abs() < 9e15 {
                format!("{}", f.round() as i64)
            } else {
                format!("{}", f)
            }
        }
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt
            .as_datetime()
            .map(|d| d.date().format("%d/%m/%Y").to_string())
            .unwrap_or_else(|| dt.to_string()),
        Data::DateTimeIso(s) => parse_access_date(s).0,
        Data::DurationIso(s) => s.trim().to_string(),
        Data::Error(_) => String::new(),
    }
}

fn cell_to_date_ddmmyyyy(cell: &Data) -> (String, Option<NaiveDate>) {
    match cell {
        Data::DateTime(dt) => {
            if let Some(d) = dt.as_datetime().map(|ndt| ndt.date()) {
                return (d.format("%d/%m/%Y").to_string(), Some(d));
            }
            parse_access_date(&dt.to_string())
        }
        Data::DateTimeIso(s) => parse_access_date(s),
        Data::Float(f) if *f >= 1.0 && *f < 2958466.0 => {
            // Excel serial date (epoch 1899-12-30 accounts for Excel 1900 leap-year bug)
            if let Some(epoch) = NaiveDate::from_ymd_opt(1899, 12, 30) {
                let d = epoch + Duration::days(f.trunc() as i64);
                return (d.format("%d/%m/%Y").to_string(), Some(d));
            }
            (String::new(), None)
        }
        Data::Int(i) if *i >= 1 && *i < 2958466 => {
            if let Some(epoch) = NaiveDate::from_ymd_opt(1899, 12, 30) {
                let d = epoch + Duration::days(*i);
                return (d.format("%d/%m/%Y").to_string(), Some(d));
            }
            (String::new(), None)
        }
        other => parse_access_date(&cell_to_text(other)),
    }
}

fn cell_to_amount(cell: &Data) -> f64 {
    match cell {
        Data::Float(f) => (*f * 100.0).round() / 100.0,
        Data::Int(i) => *i as f64,
        other => {
            let txt = cell_to_text(other);
            let cleaned: String = txt
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                .collect();
            let val = cleaned.parse::<f64>().unwrap_or(0.0);
            (val * 100.0).round() / 100.0
        }
    }
}

struct SheetTable {
    headers: HashMap<String, usize>,
    rows: Vec<Vec<Data>>,
}

impl SheetTable {
    fn from_bytes(bytes: &[u8], filename: &str) -> Result<Self, String> {
        let lower = filename.to_ascii_lowercase();
        if lower.ends_with(".csv") || lower.ends_with(".txt") {
            let text = String::from_utf8_lossy(bytes);
            let mut csv_rows = parse_csv_records(&text);
            if csv_rows.is_empty() {
                return Err("Uploaded CSV file is empty.".to_string());
            }
            let header_strs = csv_rows.remove(0);
            let mut headers = HashMap::new();
            for (i, h) in header_strs.iter().enumerate() {
                let k = norm_col(h);
                if !k.is_empty() {
                    headers.insert(k, i);
                }
            }
            let rows = csv_rows
                .into_iter()
                .map(|r| r.into_iter().map(Data::String).collect())
                .collect();
            return Ok(Self { headers, rows });
        }

        let mut wb = open_workbook_auto_from_rs(Cursor::new(bytes))
            .map_err(|e| format!("Could not read Excel workbook '{}': {}", filename, e))?;
        let sheet_name = wb
            .sheet_names()
            .first()
            .cloned()
            .ok_or_else(|| "Excel workbook has no worksheets.".to_string())?;
        let range = wb
            .worksheet_range(&sheet_name)
            .map_err(|e| format!("Failed reading worksheet '{}': {}", sheet_name, e))?;

        let mut all_rows: Vec<Vec<Data>> = range
            .rows()
            .map(|r| r.to_vec())
            .filter(|r| r.iter().any(|c| !matches!(c, Data::Empty)))
            .collect();

        if all_rows.is_empty() {
            return Err("Worksheet is empty.".to_string());
        }

        let header_row = all_rows.remove(0);
        let mut headers = HashMap::new();
        for (i, cell) in header_row.iter().enumerate() {
            let k = norm_col(&cell_to_text(cell));
            if !k.is_empty() {
                headers.insert(k, i);
            }
        }
        Ok(Self {
            headers,
            rows: all_rows,
        })
    }

    fn cell<'a>(&self, row: &'a [Data], candidates: &[&str]) -> Option<&'a Data> {
        for cand in candidates {
            if let Some(&idx) = self.headers.get(*cand) {
                if let Some(c) = row.get(idx) {
                    return Some(c);
                }
            }
        }
        None
    }

    fn text(&self, row: &[Data], candidates: &[&str]) -> String {
        self.cell(row, candidates)
            .map(cell_to_text)
            .unwrap_or_default()
    }

    fn date(&self, row: &[Data], candidates: &[&str]) -> (String, Option<NaiveDate>) {
        self.cell(row, candidates)
            .map(cell_to_date_ddmmyyyy)
            .unwrap_or_default()
    }

    fn amount(&self, row: &[Data], candidates: &[&str]) -> f64 {
        self.cell(row, candidates)
            .map(cell_to_amount)
            .unwrap_or(0.0)
    }
}

fn build_sample_xlsx(
    sheet_name: &str,
    headers: &[(&str, f64)],
    sample_rows: &[Vec<&str>],
    numeric_cols: &[usize],
) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let sheet = wb.add_worksheet();
    sheet.set_name(sheet_name).map_err(|e| e.to_string())?;

    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x0F2A44))
        .set_border(FormatBorder::Thin)
        .set_align(FormatAlign::Center);

    let text_fmt = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_num_format("@")
        .set_align(FormatAlign::Left);

    let num_fmt = Format::new()
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(0xCBD5E1))
        .set_num_format("#,##0.00")
        .set_align(FormatAlign::Right);

    for (col, (title, width)) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(0, col as u16, *title, &header_fmt)
            .map_err(|e| e.to_string())?;
        sheet
            .set_column_width(col as u16, *width)
            .map_err(|e| e.to_string())?;
    }

    for (r_idx, row) in sample_rows.iter().enumerate() {
        let excel_row = (r_idx + 1) as u32;
        for (c_idx, val) in row.iter().enumerate() {
            if numeric_cols.contains(&c_idx) {
                let n = val.parse::<f64>().unwrap_or(0.0);
                sheet
                    .write_number_with_format(excel_row, c_idx as u16, n, &num_fmt)
                    .map_err(|e| e.to_string())?;
            } else {
                sheet
                    .write_string_with_format(excel_row, c_idx as u16, *val, &text_fmt)
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    wb.save_to_buffer()
        .map_err(|e| format!("Failed generating sample Excel: {}", e))
}

fn sanitize_excel_sheet_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '\\' | '/' | '?' | '*' | '[' | ']' | ':' => ' ',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let truncated: String = cleaned.chars().take(31).collect();
    if truncated.trim().is_empty() {
        "Batch Bills".to_string()
    } else {
        truncated.trim().to_string()
    }
}

pub fn sample_batch_excel_for_bill_type(
    bill_type_code: &str,
    display_name: &str,
) -> Result<Vec<u8>, String> {
    let raw_sheet = if bill_type_code.trim().eq_ignore_ascii_case("STANDARD")
        || bill_type_code.trim().is_empty()
    {
        "Standard Bills".to_string()
    } else if display_name.trim().is_empty() {
        format!("{} Bills", bill_type_code.trim())
    } else if display_name.to_ascii_lowercase().contains("bill") {
        display_name.trim().to_string()
    } else {
        format!("{} Bills", display_name.trim())
    };
    let sheet_name = sanitize_excel_sheet_name(&raw_sheet);

    build_sample_xlsx(
        &sheet_name,
        &[
            ("BILL NO", 22.0),
            ("BILL DATE", 14.0),
            ("SANCTION NO", 16.0),
            ("SANCTION DATE", 15.0),
            ("DESCRIPTION", 40.0),
            ("HOA", 28.0),
            ("AMOUNT", 15.0),
        ],
        &[
            vec![
                "01000252438/26-27",
                "04/08/2026",
                "4546",
                "04/08/2026",
                "SD AND CESS TRANSFER TO HOLDING A/C",
                "38-4225-04-277-021-53-00-V",
                "10826.00",
            ],
            vec![
                "01000252439/26-27",
                "05/08/2026",
                "4550",
                "05/08/2026",
                "OFFICE CONTINGENCY EXPENSES",
                "07-2225-01-800-006-00-02-00-V",
                "4500.00",
            ],
        ],
        &[6],
    )
}

pub fn sample_standard_batch_excel() -> Result<Vec<u8>, String> {
    sample_batch_excel_for_bill_type("STANDARD", "Standard")
}

pub fn sample_emd_rows_excel() -> Result<Vec<u8>, String> {
    build_sample_xlsx(
        "EMD Agencies",
        &[
            ("AGENCY", 28.0),
            ("GRN NO", 24.0),
            ("CHALLAN NO", 18.0),
            ("CHALLAN DATE", 15.0),
            ("AMOUNT", 15.0),
        ],
        &[
            vec![
                "AMIT NATH",
                "192026270160423054",
                "8443114167",
                "29/07/2026",
                "3885.00",
            ],
            vec![
                "AMIT NATH",
                "192026270160422974",
                "8443114713",
                "29/07/2026",
                "6594.00",
            ],
            vec![
                "AMIT NATH",
                "192026270160423004",
                "8443114714",
                "29/07/2026",
                "6410.00",
            ],
        ],
        &[4],
    )
}

pub fn sample_pba_rows_excel() -> Result<Vec<u8>, String> {
    build_sample_xlsx(
        "PBA Beneficiaries",
        &[("PBA BENEFICIARY DETAILS", 58.0), ("AMOUNT", 15.0)],
        &[
            vec![
                "PBA BENEFICIARY ID- WB120380903 NAME- SURENDRA NATHMANDAL",
                "60000.00",
            ],
            vec![
                "PBA BENEFICIARY ID- WB119607455 NAME- SHANKAR MALLICK",
                "60000.00",
            ],
        ],
        &[1],
    )
}

pub fn import_standard_batch_excel(
    conn: &mut Connection,
    bytes: &[u8],
    filename: &str,
    default_fy: Option<&str>,
    bill_type: Option<&str>,
) -> Result<BatchBillImportSummary, String> {
    let target_bill_type = bill_type
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "STANDARD".to_string());

    let active_type: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            [&target_bill_type],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if active_type == 0 {
        return Err(format!(
            "Bill type '{}' does not exist or is inactive.",
            target_bill_type
        ));
    }

    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut warnings = Vec::new();
    let mut rows_processed = 0usize;

    struct PendingBill {
        bill_no: String,
        bill_date: String,
        sanction_no: String,
        sanction_date: String,
        hoa: String,
        fy: String,
        beneficiaries: Vec<BeneficiaryInput>,
    }

    let mut grouped: BTreeMap<String, PendingBill> = BTreeMap::new();
    let mut insertion_order: Vec<String> = Vec::new();

    for (idx, row) in table.rows.iter().enumerate() {
        let bill_no = table.text(row, &["billno", "billnumber"]);
        let hoa = sanitize_hoa(&table.text(row, &["hoa", "headofaccount", "hoaaccounting"]));
        let desc = table.text(
            row,
            &["description", "beneficiaryname", "particulars", "payee"],
        );
        let amount = table.amount(row, &["amount", "amt"]);

        if bill_no.is_empty() {
            warnings.push(format!("Row {} skipped: missing BILL NO.", idx + 2));
            continue;
        }
        if hoa.is_empty() {
            warnings.push(format!(
                "Row {} ({}) skipped: missing HOA.",
                idx + 2,
                bill_no
            ));
            continue;
        }
        if desc.is_empty() || amount <= 0.0 {
            warnings.push(format!(
                "Row {} ({}) skipped: missing DESCRIPTION or Amount <= 0.",
                idx + 2,
                bill_no
            ));
            continue;
        }

        let (bill_date_raw, bill_d) = table.date(row, &["billdate"]);
        let (sanc_date_raw, sanc_d) = table.date(row, &["sanctiondate"]);
        let bill_date = if bill_date_raw.is_empty() {
            sanc_date_raw.clone()
        } else {
            bill_date_raw
        };
        let sanction_date = if sanc_date_raw.is_empty() {
            bill_date.clone()
        } else {
            sanc_date_raw
        };
        let sanction_no = table.text(row, &["sanctionno", "sanctionorderno", "memono"]);

        let fy = if sanc_d.is_some() || bill_d.is_some() {
            infer_fy(sanc_d, bill_d, &bill_no)
        } else if let Some(dfy) = default_fy.filter(|s| !s.trim().is_empty() && *s != "ALL") {
            dfy.trim().to_string()
        } else {
            infer_fy(None, None, &bill_no)
        };

        let grn_number = table.text(row, &["grnno", "grnnumber", "grn"]);
        let challan_no = table.text(row, &["challanno", "challan"]);
        let (challan_date, _) = table.date(row, &["challandate"]);

        rows_processed += 1;
        if let Some(existing) = grouped.get_mut(&bill_no) {
            existing.beneficiaries.push(BeneficiaryInput {
                beneficiary_name: desc,
                amount,
                grn_number,
                challan_no,
                challan_date,
            });
        } else {
            insertion_order.push(bill_no.clone());
            grouped.insert(
                bill_no.clone(),
                PendingBill {
                    bill_no,
                    bill_date,
                    sanction_no,
                    sanction_date,
                    hoa,
                    fy,
                    beneficiaries: vec![BeneficiaryInput {
                        beneficiary_name: desc,
                        amount,
                        grn_number,
                        challan_no,
                        challan_date,
                    }],
                },
            );
        }
    }

    if grouped.is_empty() {
        return Err("No valid bill rows found in the uploaded file. Check column headers: BILL NO, BILL DATE, SANCTION NO, SANCTION DATE, DESCRIPTION, HOA, AMOUNT.".to_string());
    }

    let mut created_bill_nos = Vec::new();
    for key in insertion_order {
        let item = grouped.remove(&key).unwrap();
        let req = CreateBillRequest {
            bill_no: item.bill_no.clone(),
            bill_date: item.bill_date,
            bill_type: target_bill_type.clone(),
            sanction_order_no: item.sanction_no,
            sanction_date: item.sanction_date,
            hoa_accounting: item.hoa,
            financial_year: item.fy,
            purpose_text: String::new(),
            it_deduction: 0.0,
            cess_deduction: 0.0,
            cgst_deduction: 0.0,
            sgst_deduction: 0.0,
            sd_deduction: 0.0,
            beneficiaries: item.beneficiaries,
            allotment_charges: Vec::new(),
            allow_overdraft: false,
        };
        match create_bill(conn, &req) {
            Ok(detail) => created_bill_nos.push(detail.bill_no),
            Err(err) => warnings.push(format!("Bill '{}': {}", item.bill_no, err)),
        }
    }

    Ok(BatchBillImportSummary {
        bills_created: created_bill_nos.len(),
        rows_processed,
        created_bill_nos,
        warnings,
    })
}

pub fn parse_emd_excel_rows(bytes: &[u8], filename: &str) -> Result<Vec<BeneficiaryInput>, String> {
    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut rows = Vec::new();

    for row in &table.rows {
        let agency = table.text(row, &["agency", "agencyname", "beneficiaryname", "payee"]);
        let grn = table.text(row, &["grnno", "grnnumber", "grn"]);
        let challan_no = table.text(row, &["challanno", "challan"]);
        let (challan_date, _) = table.date(row, &["challandate", "date"]);
        let amount = table.amount(row, &["amount", "amt"]);

        if agency.is_empty() || amount <= 0.0 {
            continue;
        }
        rows.push(BeneficiaryInput {
            beneficiary_name: agency,
            amount,
            grn_number: grn,
            challan_no,
            challan_date,
        });
    }

    if rows.is_empty() {
        return Err("No valid EMD rows found. Expected columns: AGENCY, GRN NO, CHALLAN NO, CHALLAN DATE, AMOUNT.".to_string());
    }
    Ok(rows)
}

pub fn parse_pba_excel_rows(bytes: &[u8], filename: &str) -> Result<Vec<BeneficiaryInput>, String> {
    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut rows = Vec::new();

    for row in &table.rows {
        let mut details = table.text(
            row,
            &[
                "pbabeneficiarydetails",
                "beneficiarydetails",
                "description",
                "beneficiaryname",
                "details",
            ],
        );
        if details.is_empty() {
            // Optional fallback if Excel has separate ID & NAME columns
            let id = table.text(row, &["id", "beneficiaryid", "pbaid"]);
            let name = table.text(row, &["name", "payee"]);
            if !id.is_empty() && !name.is_empty() {
                details = format!("PBA BENEFICIARY ID- {} NAME- {}", id, name);
            } else if !name.is_empty() {
                details = name;
            }
        }
        let amount = table.amount(row, &["amount", "amt"]);
        if details.is_empty() || amount <= 0.0 {
            continue;
        }
        rows.push(BeneficiaryInput {
            beneficiary_name: details,
            amount,
            grn_number: String::new(),
            challan_no: String::new(),
            challan_date: String::new(),
        });
    }

    if rows.is_empty() {
        return Err("No valid PBA beneficiary rows found. Expected columns: PBA BENEFICIARY DETAILS, AMOUNT.".to_string());
    }
    Ok(rows)
}

fn parse_wbjit_fy(raw: &str, sanc_date: Option<NaiveDate>) -> String {
    let trimmed = raw.trim();
    if trimmed.len() == 4 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return format!("20{}-20{}", &trimmed[0..2], &trimmed[2..4]);
    }
    if trimmed.len() == 9
        && trimmed.chars().nth(4) == Some('-')
        && trimmed[..4].chars().all(|c| c.is_ascii_digit())
        && trimmed[5..].chars().all(|c| c.is_ascii_digit())
    {
        return trimmed.to_string();
    }
    infer_fy(sanc_date, None, "")
}

/// Parses daily WBJIT Allotment Excel downloads (`AllotmentList*.xlsx`) with columns:
/// `AgencyCode`, `AgencyName`, `HOA`, `SanctionNo`, `SanctionDate`, `BudgetAllotmentAmount`, `Withdrawals`, `FinancialYearId`.
pub fn parse_wbjit_allotment_excel(
    bytes: &[u8],
    filename: &str,
    override_fy: Option<&str>,
) -> Result<PdfParsePreview, String> {
    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut records = Vec::new();
    let mut warnings = Vec::new();
    let mut seen_keys = HashSet::new();
    let mut fy_counts: HashMap<String, usize> = HashMap::new();
    let mut preview_lines = vec![
        format!(
            "WBJIT Allotment Excel: {} ({} raw rows)",
            filename,
            table.rows.len()
        ),
        "SanctionNo | SanctionDate | HOA | AgencyName | Amount".to_string(),
    ];

    for (idx, row) in table.rows.iter().enumerate() {
        let hoa_raw = table.text(row, &["hoa", "headofaccount", "hoaaccounting"]);
        let hoa_accounting = sanitize_hoa(&hoa_raw);
        let sanction_no = table.text(
            row,
            &[
                "sanctionno",
                "sanctionorderno",
                "allotmentid",
                "wbifmsallotmentid",
            ],
        );
        let agency_code = table.text(row, &["agencycode"]);
        let agency_name = table.text(row, &["agencyname", "agency"]);
        let (sanc_date_str, sanc_d) = table.date(row, &["sanctiondate", "allotmentdate"]);
        let allotted_amount = table.amount(
            row,
            &[
                "budgetallotmentamount",
                "allottedamount",
                "amount",
                "provisionalreleaseamount",
            ],
        );
        let withdrawal = table.amount(row, &["withdrawals", "withdrawal"]);
        let fy_raw = table.text(row, &["financialyearid", "financialyear", "fy"]);

        if hoa_accounting.is_empty() && sanction_no.is_empty() {
            continue;
        }
        if hoa_accounting.is_empty() || sanction_no.is_empty() {
            warnings.push(format!(
                "Row {} skipped: missing HOA ('{}') or SanctionNo ('{}').",
                idx + 2,
                hoa_raw,
                sanction_no
            ));
            continue;
        }
        if allotted_amount <= 0.0 && withdrawal <= 0.0 {
            warnings.push(format!(
                "Row {} ({} / {}) skipped: BudgetAllotmentAmount is 0.",
                idx + 2,
                sanction_no,
                agency_name
            ));
            continue;
        }

        let fy = if let Some(ov) = override_fy
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != "ALL")
        {
            ov.to_string()
        } else {
            parse_wbjit_fy(&fy_raw, sanc_d)
        };
        *fy_counts.entry(fy.clone()).or_insert(0) += 1;

        let agency_suffix = if !agency_code.is_empty() {
            agency_code.clone()
        } else {
            agency_name.clone()
        };
        let allotment_key = if !agency_suffix.is_empty() {
            format!("{}|{}|{}", hoa_accounting, sanction_no, agency_suffix)
        } else {
            format!("{}|{}", hoa_accounting, sanction_no)
        };

        if !seen_keys.insert(allotment_key.clone()) {
            warnings.push(format!(
                "Row {} skipped: duplicate key '{}' inside uploaded Excel.",
                idx + 2,
                allotment_key
            ));
            continue;
        }

        if preview_lines.len() < 32 {
            preview_lines.push(format!(
                "{} | {} | {} | {} | {:.2}",
                sanction_no, sanc_date_str, hoa_accounting, agency_name, allotted_amount
            ));
        }

        records.push(ParsedAllotmentRow {
            allotment_key,
            wbifms_allotment_id: sanction_no,
            hoa_wbifms_raw: hoa_raw,
            hoa_accounting,
            financial_year: fy,
            allotment_date: sanc_date_str,
            memo_no: String::new(),
            agency_name,
            remarks: String::new(),
            allotted_amount,
            withdrawal,
        });
    }

    if records.is_empty() {
        return Err(
            "No valid WBJIT allotment rows found. Expected columns: HOA, SanctionNo, SanctionDate, BudgetAllotmentAmount (plus AgencyName/AgencyCode)."
                .to_string(),
        );
    }

    let detected_fy = override_fy
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "ALL")
        .or_else(|| {
            fy_counts
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(fy, _)| fy)
        })
        .unwrap_or_else(|| infer_fy(None, None, ""));

    Ok(PdfParsePreview {
        detected_fy,
        records,
        warnings,
        raw_text_preview: preview_lines.join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::add_manual_allotment;
    use crate::db::{get_dashboard_stats, open_and_init_db};
    use crate::models::ManualAllotmentInput;

    #[test]
    fn test_sample_excels_roundtrip_and_hoa_expenditure() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_excel_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        // Add allotment under 38-4225-04-277-021-53-00-V
        add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "1001".into(),
                hoa_raw_or_accounting: "38-4225-04-277-021-53-00-V".into(),
                hoa_description: Some("Transfer HOA".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/04/2026".into(),
                memo_no: "M-1".into(),
                agency_name: String::new(),
                remarks: String::new(),
                allotted_amount: 50000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        // 1. Standard batch sample roundtrip (no allotment_charges!)
        let std_bytes = sample_standard_batch_excel().unwrap();
        let summary = import_standard_batch_excel(
            &mut conn,
            &std_bytes,
            "Sample_Standard_Batch_Bills.xlsx",
            Some("2026-2027"),
            Some("STANDARD"),
        )
        .unwrap();
        assert_eq!(summary.bills_created, 2);

        // Verify 0100* bill numbers stay as the user-selected bill type (no automatic WBJIT prefix rule)
        let bills = crate::db::list_bills(&conn, Some("2026-2027")).unwrap();
        assert!(bills
            .iter()
            .any(|b| b.bill_no == "01000252438/26-27" && b.bill_type == "STANDARD"));

        // Verify HOA closing balance counts bill expenditure even without allotment charge mapping!
        let stats = get_dashboard_stats(&conn, "2026-2027").unwrap();
        let hoa1 = stats
            .hoa_balances
            .iter()
            .find(|h| h.hoa_accounting == "38-4225-04-277-021-00-53-00-V")
            .unwrap();
        assert_eq!(hoa1.total_net_allotted, 50000.0);
        assert_eq!(hoa1.total_expenditure, 10826.0);
        assert_eq!(hoa1.closing_balance, 39174.0);

        // HOA with bill only (no allotment) also appears with negative closing balance
        let hoa2 = stats
            .hoa_balances
            .iter()
            .find(|h| h.hoa_accounting == "07-2225-01-800-006-00-02-00-V")
            .unwrap();
        assert_eq!(hoa2.total_expenditure, 4500.0);
        assert_eq!(hoa2.closing_balance, -4500.0);

        // 1b. Manually created bill type sample template & batch import roundtrip
        crate::db::save_bill_type(
            &mut conn,
            &crate::models::BillTypeConfig {
                code: "WORKS".into(),
                display_name: "Works Bill".into(),
                entry_mode: "STANDARD".into(),
                active: true,
                template_source: String::new(),
            },
        )
        .unwrap();
        let custom_sample_bytes = sample_batch_excel_for_bill_type("WORKS", "Works Bill").unwrap();
        let custom_table =
            SheetTable::from_bytes(&custom_sample_bytes, "Sample_WORKS_Batch_Bills.xlsx").unwrap();
        assert_eq!(custom_table.rows.len(), 2);

        let custom_csv = b"BILL NO,BILL DATE,SANCTION NO,SANCTION DATE,DESCRIPTION,HOA,AMOUNT\n\
0100999/26-27,06/08/2026,4560,06/08/2026,ROAD REPAIR WORKS,38-4225-04-277-021-53-00-V,2500.00\n";
        let custom_summary = import_standard_batch_excel(
            &mut conn,
            custom_csv,
            "works_batch.csv",
            Some("2026-2027"),
            Some("WORKS"),
        )
        .unwrap();
        assert_eq!(custom_summary.bills_created, 1);
        let updated_bills = crate::db::list_bills(&conn, Some("2026-2027")).unwrap();
        assert!(updated_bills
            .iter()
            .any(|b| b.bill_no == "0100999/26-27" && b.bill_type == "WORKS"));

        // 2. EMD sample roundtrip
        let emd_bytes = sample_emd_rows_excel().unwrap();
        let emd_rows = parse_emd_excel_rows(&emd_bytes, "Sample_EMD_Agencies.xlsx").unwrap();
        assert_eq!(emd_rows.len(), 3);
        assert_eq!(emd_rows[0].challan_date, "29/07/2026");

        // 3. PBA sample roundtrip
        let pba_bytes = sample_pba_rows_excel().unwrap();
        let pba_rows = parse_pba_excel_rows(&pba_bytes, "Sample_PBA_Beneficiaries.xlsx").unwrap();
        assert_eq!(pba_rows.len(), 2);
        assert_eq!(pba_rows[0].amount, 60000.0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wbjit_allotment_excel_multi_agency_and_insert_only_daily_upload() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_wbjit_allot_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let day1_xlsx = build_sample_xlsx(
            "AllotmentList",
            &[
                ("AgencyCode", 16.0),
                ("AgencyName", 24.0),
                ("HOA", 28.0),
                ("SanctionNo", 28.0),
                ("SanctionDate", 14.0),
                ("BudgetAllotmentAmount", 18.0),
                ("Withdrawals", 12.0),
                ("FinancialYearId", 12.0),
            ],
            &[
                vec![
                    "WBNA00007715",
                    "GPO JOANIA",
                    "40-2505-02-789-011-31-02-V",
                    "D-WB2962026120221032029171",
                    "2026-12-11",
                    "102000",
                    "",
                    "2627",
                ],
                vec![
                    "WBNA00007717",
                    "GPO RUIPUKUR",
                    "40-2505-02-789-011-31-02-V",
                    "D-WB2962026120221032029171",
                    "2026-12-11",
                    "145000",
                    "",
                    "2627",
                ],
            ],
            &[5],
        )
        .unwrap();

        let preview1 = parse_wbjit_allotment_excel(&day1_xlsx, "AllotmentList.xlsx", None).unwrap();
        assert_eq!(preview1.detected_fy, "2026-2027");
        assert_eq!(preview1.records.len(), 2);
        assert_eq!(preview1.records[0].allotment_date, "11/12/2026");
        assert_eq!(preview1.records[0].agency_name, "GPO JOANIA");
        assert_ne!(
            preview1.records[0].allotment_key,
            preview1.records[1].allotment_key
        );

        let commit1 = crate::db::insert_new_allotments_only(
            &mut conn,
            &preview1.records,
            preview1.warnings.clone(),
        )
        .unwrap();
        assert_eq!(commit1.inserted_count, 2);
        assert_eq!(commit1.unchanged_count, 0);

        // Day 2 upload contains same 2 sanctions (even if amount changed in Excel) + 1 brand-new sanction
        let day2_xlsx = build_sample_xlsx(
            "AllotmentList",
            &[
                ("AgencyCode", 16.0),
                ("AgencyName", 24.0),
                ("HOA", 28.0),
                ("SanctionNo", 28.0),
                ("SanctionDate", 14.0),
                ("BudgetAllotmentAmount", 18.0),
                ("Withdrawals", 12.0),
                ("FinancialYearId", 12.0),
            ],
            &[
                vec![
                    "WBNA00007715",
                    "GPO JOANIA",
                    "40-2505-02-789-011-31-02-V",
                    "D-WB2962026120221032029171",
                    "2026-12-11",
                    "999999",
                    "",
                    "2627",
                ],
                vec![
                    "WBNA00007717",
                    "GPO RUIPUKUR",
                    "40-2505-02-789-011-31-02-V",
                    "D-WB2962026120221032029171",
                    "2026-12-11",
                    "145000",
                    "",
                    "2627",
                ],
                vec![
                    "WBNA00007706",
                    "GPO ASANNAGAR",
                    "40-2505-02-789-011-31-02-V",
                    "D-WB2962026120221032099999",
                    "2026-12-15",
                    "55000",
                    "",
                    "2627",
                ],
            ],
            &[5],
        )
        .unwrap();

        let preview2 =
            parse_wbjit_allotment_excel(&day2_xlsx, "AllotmentList_day2.xlsx", None).unwrap();
        let commit2 = crate::db::insert_new_allotments_only(
            &mut conn,
            &preview2.records,
            preview2.warnings.clone(),
        )
        .unwrap();
        assert_eq!(commit2.inserted_count, 1);
        assert_eq!(commit2.unchanged_count, 2);
        assert_eq!(commit2.updated_count, 0);

        // Existing sanction amount must remain 102000 (insert-only never overwrote existing sanction)
        let saved = crate::db::list_allotments(&conn, Some("2026-2027"), None).unwrap();
        assert_eq!(saved.len(), 3);
        let joania = saved
            .iter()
            .find(|a| a.agency_name == "GPO JOANIA")
            .unwrap();
        assert_eq!(joania.allotted_amount, 102000.0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
