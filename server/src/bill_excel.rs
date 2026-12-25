use crate::access_import::{infer_fy, parse_access_date, parse_csv_records};
use crate::db::{
    create_bill, normalize_bill_status, normalize_file_prep_status,
};
use crate::models::{
    BatchBillImportSummary, BeneficiaryInput, BillAllotmentChargeInput, BillFtoInput,
    CreateBillRequest, ExcelRowsParseResult, ParsedAllotmentRow, PdfParsePreview,
    VbgramgFtoSyncSummary,
};
use crate::pdf_parser::sanitize_hoa;
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use chrono::{Duration, NaiveDate};
use rusqlite::Connection;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Workbook};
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
                if val.starts_with('=') {
                    sheet
                        .write_formula_with_format(excel_row, c_idx as u16, Formula::new(*val), &num_fmt)
                        .map_err(|e| e.to_string())?;
                } else {
                    let n = val.parse::<f64>().unwrap_or(0.0);
                    sheet
                        .write_number_with_format(excel_row, c_idx as u16, n, &num_fmt)
                        .map_err(|e| e.to_string())?;
                }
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

pub fn sample_pba_batch_excel(display_name: &str) -> Result<Vec<u8>, String> {
    let raw_sheet = if display_name.trim().is_empty() {
        "PBA Batch Bills".to_string()
    } else {
        format!("{} Batch", display_name.trim())
    };
    let sheet_name = sanitize_excel_sheet_name(&raw_sheet);

    build_sample_xlsx(
        &sheet_name,
        &[
            ("HOA", 28.0),
            ("BILL NO", 22.0),
            ("BILL DATE", 14.0),
            ("SANCTION NO", 16.0),
            ("SANCTION DATE", 15.0),
            ("ALLOTMENT ID", 22.0),
            ("PURPOSE", 28.0),
            ("PBA BENEFICIARY DETAILS", 54.0),
            ("AMOUNT", 15.0),
            ("IT", 12.0),
            ("CESS", 12.0),
            ("CGST", 12.0),
            ("SGST", 12.0),
            ("SD", 12.0),
            ("NET AMOUNT", 16.0),
        ],
        &[
            vec![
                "40-2216-03-002-001-35-00-V",
                "158-PBA/KGR-I/26-27",
                "11/08/2026",
                "4693",
                "11/08/2026",
                "",
                "Beneficiary disbursement (Optional)",
                "PBA BENEFICIARY ID- WB120380903 NAME- SURENDRA NATHMANDAL",
                "60000.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=I2-SUM(J2:N2)",
            ],
            vec![
                "40-2216-03-002-001-35-00-V",
                "158-PBA/KGR-I/26-27",
                "11/08/2026",
                "4693",
                "11/08/2026",
                "",
                "",
                "PBA BENEFICIARY ID- WB119607455 NAME- SHANKAR MALLICK",
                "60000.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=I3-SUM(J3:N3)",
            ],
        ],
        &[8, 9, 10, 11, 12, 13, 14],
    )
}

pub fn sample_batch_excel_for_bill_type(
    bill_type_code: &str,
    display_name: &str,
    entry_mode: &str,
) -> Result<Vec<u8>, String> {
    if entry_mode.trim().eq_ignore_ascii_case("BENEFICIARY")
        || bill_type_code.trim().eq_ignore_ascii_case("BENEFICIARY")
    {
        return sample_pba_batch_excel(display_name);
    }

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
            ("PURPOSE", 26.0),
            ("DESCRIPTION", 40.0),
            ("HOA", 28.0),
            ("ALLOTMENT ID", 22.0),
            ("AMOUNT", 15.0),
            ("IT", 12.0),
            ("CESS", 12.0),
            ("CGST", 12.0),
            ("SGST", 12.0),
            ("SD", 12.0),
            ("NET AMOUNT", 16.0),
        ],
        &[
            vec![
                "01000252438/26-27",
                "04/08/2026",
                "4546",
                "04/08/2026",
                "",
                "SD AND CESS TRANSFER TO HOLDING A/C",
                "38-4225-04-277-021-53-00-V",
                "",
                "10826.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=I2-SUM(J2:N2)",
            ],
            vec![
                "01000252439/26-27",
                "05/08/2026",
                "4550",
                "05/08/2026",
                "Office contingency",
                "OFFICE CONTINGENCY EXPENSES",
                "07-2225-01-800-006-00-02-00-V",
                "",
                "4500.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=I3-SUM(J3:N3)",
            ],
        ],
        &[8, 9, 10, 11, 12, 13, 14],
    )
}

pub fn sample_standard_batch_excel() -> Result<Vec<u8>, String> {
    sample_batch_excel_for_bill_type("STANDARD", "Standard", "STANDARD")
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
            ("IT", 12.0),
            ("CESS", 12.0),
            ("CGST", 12.0),
            ("SGST", 12.0),
            ("SD", 12.0),
            ("NET AMOUNT", 16.0),
        ],
        &[
            vec![
                "AMIT NATH",
                "192026270160423054",
                "8443114167",
                "29/07/2026",
                "3885.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=E2-SUM(F2:J2)",
            ],
            vec![
                "AMIT NATH",
                "192026270160422974",
                "8443114713",
                "29/07/2026",
                "6594.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=E3-SUM(F3:J3)",
            ],
            vec![
                "AMIT NATH",
                "192026270160423004",
                "8443114714",
                "29/07/2026",
                "6410.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=E4-SUM(F4:J4)",
            ],
        ],
        &[4, 5, 6, 7, 8, 9, 10],
    )
}

pub fn sample_pba_rows_excel() -> Result<Vec<u8>, String> {
    build_sample_xlsx(
        "PBA Beneficiaries",
        &[
            ("PBA BENEFICIARY DETAILS", 58.0),
            ("AMOUNT", 15.0),
            ("IT", 12.0),
            ("CESS", 12.0),
            ("CGST", 12.0),
            ("SGST", 12.0),
            ("SD", 12.0),
            ("NET AMOUNT", 16.0),
        ],
        &[
            vec![
                "PBA BENEFICIARY ID- WB120380903 NAME- SURENDRA NATHMANDAL",
                "60000.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=B2-SUM(C2:G2)",
            ],
            vec![
                "PBA BENEFICIARY ID- WB119607455 NAME- SHANKAR MALLICK",
                "60000.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "0.00",
                "=B3-SUM(C3:G3)",
            ],
        ],
        &[1, 2, 3, 4, 5, 6, 7],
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
        purpose_text: String,
        allotment_ref: String,
        it_deduction: f64,
        cess_deduction: f64,
        cgst_deduction: f64,
        sgst_deduction: f64,
        sd_deduction: f64,
        beneficiaries: Vec<BeneficiaryInput>,
    }

    let mut grouped: BTreeMap<String, PendingBill> = BTreeMap::new();
    let mut insertion_order: Vec<String> = Vec::new();
    let round2 = |v: f64| (v * 100.0).round() / 100.0;

    for (idx, row) in table.rows.iter().enumerate() {
        let bill_no = table.text(row, &["billno", "billnumber"]);
        let hoa = sanitize_hoa(&table.text(row, &["hoa", "headofaccount", "hoaaccounting"]));
        let mut desc = table.text(
            row,
            &[
                "description",
                "pbabeneficiarydetails",
                "beneficiarydetails",
                "beneficiaryname",
                "particulars",
                "payee",
                "details",
                "agency",
                "agencyname",
            ],
        );
        if desc.is_empty() {
            let id = table.text(row, &["id", "beneficiaryid", "pbaid"]);
            let name = table.text(row, &["name"]);
            if !id.is_empty() && !name.is_empty() {
                desc = format!("PBA BENEFICIARY ID- {} NAME- {}", id, name);
            } else if !name.is_empty() {
                desc = name;
            }
        }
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
                "Row {} ({}) skipped: missing DESCRIPTION/BENEFICIARY or Amount <= 0.",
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
        let purpose = table.text(row, &["purpose", "purposetext"]);
        let allot_ref = table.text(row, &["allotmentid", "allotmentkey", "wbifmsallotmentid"]);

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

        let it_val = table.amount(row, &["it", "itdeduction", "incometax", "tds"]).max(0.0);
        let cess_val = table.amount(row, &["cess", "cessdeduction", "labourcess"]).max(0.0);
        let cgst_val = table.amount(row, &["cgst", "cgstdeduction"]).max(0.0);
        let sgst_val = table.amount(row, &["sgst", "sgstdeduction"]).max(0.0);
        let sd_val = table.amount(row, &["sd", "sddeduction", "securitydeposit"]).max(0.0);

        rows_processed += 1;
        if let Some(existing) = grouped.get_mut(&bill_no) {
            if existing.purpose_text.is_empty() && !purpose.is_empty() {
                existing.purpose_text = purpose;
            }
            if existing.allotment_ref.is_empty() && !allot_ref.is_empty() {
                existing.allotment_ref = allot_ref;
            }
            existing.it_deduction = round2(existing.it_deduction + it_val);
            existing.cess_deduction = round2(existing.cess_deduction + cess_val);
            existing.cgst_deduction = round2(existing.cgst_deduction + cgst_val);
            existing.sgst_deduction = round2(existing.sgst_deduction + sgst_val);
            existing.sd_deduction = round2(existing.sd_deduction + sd_val);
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
                    purpose_text: purpose,
                    allotment_ref: allot_ref,
                    it_deduction: round2(it_val),
                    cess_deduction: round2(cess_val),
                    cgst_deduction: round2(cgst_val),
                    sgst_deduction: round2(sgst_val),
                    sd_deduction: round2(sd_val),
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
        return Err("No valid bill rows found in the uploaded file. Check column headers and required fields (HOA, BILL NO, DESCRIPTION/BENEFICIARY DETAILS, AMOUNT).".to_string());
    }

    let mut created_bill_nos = Vec::new();
    for key in insertion_order {
        let item = grouped.remove(&key).unwrap();
        let allotment_charges = if item.allotment_ref.is_empty() {
            Vec::new()
        } else {
            let gross_total: f64 = item.beneficiaries.iter().map(|b| b.amount).sum();
            match resolve_allotment_key_for_import(
                conn,
                &item.allotment_ref,
                &item.hoa,
                &item.fy,
            ) {
                Ok(resolved_key) => vec![BillAllotmentChargeInput {
                    allotment_key: resolved_key,
                    amount_charged: round2(gross_total),
                }],
                Err(msg) => {
                    warnings.push(format!("Bill '{}': {}", item.bill_no, msg));
                    continue;
                }
            }
        };
        let req = CreateBillRequest {
            bill_no: item.bill_no.clone(),
            bill_date: item.bill_date,
            bill_type: target_bill_type.clone(),
            sanction_order_no: item.sanction_no,
            sanction_date: item.sanction_date,
            hoa_accounting: item.hoa,
            financial_year: item.fy,
            purpose_text: item.purpose_text,
            gp_name: String::new(),
            vbgramg_bill_type: String::new(),
            bill_status: String::new(),
            file_prep_status: String::new(),
            it_deduction: item.it_deduction,
            cess_deduction: item.cess_deduction,
            cgst_deduction: item.cgst_deduction,
            sgst_deduction: item.sgst_deduction,
            sd_deduction: item.sd_deduction,
            beneficiaries: item.beneficiaries,
            ftos: Vec::new(),
            allotment_charges,
            ..Default::default()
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

pub fn parse_emd_excel_with_deductions(
    bytes: &[u8],
    filename: &str,
) -> Result<ExcelRowsParseResult, String> {
    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut rows = Vec::new();
    let mut it = 0.0_f64;
    let mut cess = 0.0_f64;
    let mut cgst = 0.0_f64;
    let mut sgst = 0.0_f64;
    let mut sd = 0.0_f64;
    let round2 = |v: f64| (v * 100.0).round() / 100.0;

    for row in &table.rows {
        let agency = table.text(row, &["agency", "agencyname", "beneficiaryname", "payee"]);
        let grn = table.text(row, &["grnno", "grnnumber", "grn"]);
        let challan_no = table.text(row, &["challanno", "challan"]);
        let (challan_date, _) = table.date(row, &["challandate", "date"]);
        let amount = table.amount(row, &["amount", "amt"]);

        if agency.is_empty() || amount <= 0.0 {
            continue;
        }
        it = round2(it + table.amount(row, &["it", "itdeduction", "incometax", "tds"]).max(0.0));
        cess = round2(cess + table.amount(row, &["cess", "cessdeduction", "labourcess"]).max(0.0));
        cgst = round2(cgst + table.amount(row, &["cgst", "cgstdeduction"]).max(0.0));
        sgst = round2(sgst + table.amount(row, &["sgst", "sgstdeduction"]).max(0.0));
        sd = round2(sd + table.amount(row, &["sd", "sddeduction", "securitydeposit"]).max(0.0));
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
    Ok(ExcelRowsParseResult {
        rows,
        it_deduction: it,
        cess_deduction: cess,
        cgst_deduction: cgst,
        sgst_deduction: sgst,
        sd_deduction: sd,
    })
}

pub fn parse_emd_excel_rows(bytes: &[u8], filename: &str) -> Result<Vec<BeneficiaryInput>, String> {
    parse_emd_excel_with_deductions(bytes, filename).map(|res| res.rows)
}

pub fn parse_pba_excel_with_deductions(
    bytes: &[u8],
    filename: &str,
) -> Result<ExcelRowsParseResult, String> {
    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut rows = Vec::new();
    let mut it = 0.0_f64;
    let mut cess = 0.0_f64;
    let mut cgst = 0.0_f64;
    let mut sgst = 0.0_f64;
    let mut sd = 0.0_f64;
    let round2 = |v: f64| (v * 100.0).round() / 100.0;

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
        it = round2(it + table.amount(row, &["it", "itdeduction", "incometax", "tds"]).max(0.0));
        cess = round2(cess + table.amount(row, &["cess", "cessdeduction", "labourcess"]).max(0.0));
        cgst = round2(cgst + table.amount(row, &["cgst", "cgstdeduction"]).max(0.0));
        sgst = round2(sgst + table.amount(row, &["sgst", "sgstdeduction"]).max(0.0));
        sd = round2(sd + table.amount(row, &["sd", "sddeduction", "securitydeposit"]).max(0.0));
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
    Ok(ExcelRowsParseResult {
        rows,
        it_deduction: it,
        cess_deduction: cess,
        cgst_deduction: cgst,
        sgst_deduction: sgst,
        sd_deduction: sd,
    })
}

pub fn parse_pba_excel_rows(bytes: &[u8], filename: &str) -> Result<Vec<BeneficiaryInput>, String> {
    parse_pba_excel_with_deductions(bytes, filename).map(|res| res.rows)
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
            allotment_type: "WBJIT".to_string(),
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
                allotment_type: String::new(),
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
        let custom_sample_bytes =
            sample_batch_excel_for_bill_type("WORKS", "Works Bill", "STANDARD").unwrap();
        let custom_table =
            SheetTable::from_bytes(&custom_sample_bytes, "Sample_WORKS_Batch_Bills.xlsx").unwrap();
        assert_eq!(custom_table.rows.len(), 2);
        assert!(custom_table.headers.contains_key("allotmentid"));

        let custom_csv = b"BILL NO,BILL DATE,SANCTION NO,SANCTION DATE,PURPOSE,DESCRIPTION,HOA,AMOUNT,IT,CESS,CGST,SGST,SD\n\
0100999/26-27,06/08/2026,4560,06/08/2026,Road maintenance,ROAD REPAIR WORKS,38-4225-04-277-021-53-00-V,2500.00,50.00,25.00,0,0,125.00\n";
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
        let works_bill = updated_bills
            .iter()
            .find(|b| b.bill_no == "0100999/26-27" && b.bill_type == "WORKS")
            .unwrap();
        assert_eq!(works_bill.purpose_text, "Road maintenance");
        assert_eq!(works_bill.it_deduction, 50.0);
        assert_eq!(works_bill.cess_deduction, 25.0);
        assert_eq!(works_bill.sd_deduction, 125.0);
        assert_eq!(works_bill.net_amount, 2300.0);

        // 1c. Beneficiary (PBA) bulk bill sample template & batch import (with optional PURPOSE & deductions)
        let pba_batch_bytes =
            sample_batch_excel_for_bill_type("BENEFICIARY", "Beneficiary (PBA)", "BENEFICIARY")
                .unwrap();
        let pba_batch_summary = import_standard_batch_excel(
            &mut conn,
            &pba_batch_bytes,
            "Sample_BENEFICIARY_Batch_Bills.xlsx",
            Some("2026-2027"),
            Some("BENEFICIARY"),
        )
        .unwrap();
        assert_eq!(pba_batch_summary.bills_created, 1);
        let pba_bill = crate::db::list_bills(&conn, Some("2026-2027"))
            .unwrap()
            .into_iter()
            .find(|b| b.bill_no == "158-PBA/KGR-I/26-27" && b.bill_type == "BENEFICIARY")
            .unwrap();
        assert_eq!(pba_bill.beneficiary_count, 2);
        assert_eq!(pba_bill.total_amount, 120000.0);
        assert_eq!(pba_bill.purpose_text, "Beneficiary disbursement (Optional)");

        // 2. EMD sample roundtrip
        let emd_bytes = sample_emd_rows_excel().unwrap();
        let emd_rows = parse_emd_excel_rows(&emd_bytes, "Sample_EMD_Agencies.xlsx").unwrap();
        assert_eq!(emd_rows.len(), 3);
        assert_eq!(emd_rows[0].challan_date, "29/07/2026");

        // 3. PBA sample roundtrip & row-level deductions parsing
        let pba_bytes = sample_pba_rows_excel().unwrap();
        let pba_rows = parse_pba_excel_rows(&pba_bytes, "Sample_PBA_Beneficiaries.xlsx").unwrap();
        assert_eq!(pba_rows.len(), 2);
        assert_eq!(pba_rows[0].amount, 60000.0);
        let pba_ded_csv = b"PBA BENEFICIARY DETAILS,AMOUNT,IT,CESS,CGST,SGST,SD\n\
PBA BENEFICIARY ID- WB1 NAME- TEST,10000.00,100,50,0,0,500\n";
        let pba_ded = parse_pba_excel_with_deductions(pba_ded_csv, "pba.csv").unwrap();
        assert_eq!(pba_ded.it_deduction, 100.0);
        assert_eq!(pba_ded.cess_deduction, 50.0);
        assert_eq!(pba_ded.sd_deduction, 500.0);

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

    #[test]
    fn batch_import_with_optional_allotment_id_charges_allotment_balance() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_batch_allotment_id_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = crate::db::open_and_init_db(&db_path).unwrap();

        let hoa = "2215-01-196-00-001-31-00-V";
        let allot = crate::db::add_manual_allotment(
            &mut conn,
            &crate::models::ManualAllotmentInput {
                wbifms_allotment_id: "ALLOT-EXCEL-77".into(),
                hoa_raw_or_accounting: hoa.into(),
                hoa_description: Some("Housing".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-77".into(),
                agency_name: "GP Alpha".into(),
                remarks: String::new(),
                allotment_type: String::new(),
                allotted_amount: 10000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        let xlsx = build_sample_xlsx(
            "Standard Bills",
            &[
                ("BILL NO", 16.0),
                ("BILL DATE", 12.0),
                ("SANCTION NO", 12.0),
                ("SANCTION DATE", 12.0),
                ("HOA", 26.0),
                ("ALLOTMENT ID", 18.0),
                ("DESCRIPTION", 24.0),
                ("AMOUNT", 12.0),
            ],
            &[vec![
                "B-XLS-101",
                "10/05/2026",
                "S-101",
                "10/05/2026",
                hoa,
                "ALLOT-EXCEL-77",
                "Solar Light",
                "2500.00",
            ]],
            &[7],
        )
        .unwrap();

        let summary = import_standard_batch_excel(
            &mut conn,
            &xlsx,
            "batch_with_allotment.xlsx",
            Some("2026-2027"),
            Some("STANDARD"),
        )
        .unwrap();
        assert_eq!(summary.bills_created, 1);

        let updated = crate::db::list_allotments(&conn, Some("2026-2027"), Some(hoa)).unwrap();
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].allotment_key, allot.allotment_key);
        assert_eq!(updated[0].total_billed, 2500.0);
        assert_eq!(updated[0].remaining_balance, 7500.0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vbgramg_excel_export_and_fto_sync_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_vbgramg_sync_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = crate::db::open_and_init_db(&db_path).unwrap();

        let hoa = "40-2505-02-101-011-00-31-02-V";
        let existing = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "01000361122/26-27".into(),
                bill_date: "28/10/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "5842".into(),
                sanction_date: "28/10/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G Wage Bill Payment of ASANNAGAR Gram Panchayat"
                        .into(),
                    amount: 104.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: Vec::new(),
                allotment_charges: Vec::new(),
                ..Default::default()
            },
        )
        .unwrap();

        let upload_xlsx = build_sample_xlsx(
            "BILL DATA",
            &[
                ("SL NO", 8.0),
                ("BILL NUMBER", 16.0),
                ("BILL DATE", 14.0),
                ("SANCTION NUMBER", 16.0),
                ("SANCTION DATE", 14.0),
                ("GP NAME", 16.0),
                ("HOA", 28.0),
                ("FTO NUMBER", 24.0),
                ("FTO AMOUNT", 14.0),
                ("STATUS", 12.0),
                ("BILL AMOUNT", 14.0),
                ("FILE PREPARATION STATUS", 22.0),
            ],
            &[
                vec![
                    "1",
                    "01000361122",
                    "28-10-2026",
                    "5842",
                    "28-10-2026",
                    "ASANNAGAR",
                    "40-2505-02-101-011-31-02-V",
                    "2026100116141108789686",
                    "104.00",
                    "PASSED",
                    "",
                    "DONE",
                ],
                vec![
                    "2",
                    "01000495959",
                    "09-12-2026",
                    "6604",
                    "09-12-2026",
                    "RUIPUKUR",
                    "40-2505-02-101-011-31-02-V",
                    "2026112715343412485646",
                    "3747.00",
                    "SUBMITTED",
                    "",
                    "PENDING",
                ],
            ],
            &[8],
        )
        .unwrap();

        let sync = sync_vbgramg_fto_excel(
            &mut conn,
            &upload_xlsx,
            "vbgramg_test.xlsx",
            Some("2026-2027"),
        )
        .unwrap();
        assert_eq!(sync.matched_bills, 1);
        assert_eq!(sync.added_bills, 1);
        assert_eq!(sync.ftos_written, 2);

        let updated_existing = crate::db::get_bill_detail(&conn, existing.bill_id).unwrap();
        assert_eq!(updated_existing.gp_name, "ASANNAGAR");
        assert_eq!(updated_existing.bill_status, "Passed");
        assert_eq!(updated_existing.file_prep_status, "Done");
        assert_eq!(updated_existing.ftos.len(), 1);
        assert_eq!(updated_existing.ftos[0].fto_no, "2026100116141108789686");

        let all_bills = crate::db::list_bills(&conn, Some("2026-2027")).unwrap();
        assert_eq!(all_bills.len(), 2);
        let details: Vec<_> = all_bills
            .iter()
            .map(|b| crate::db::get_bill_detail(&conn, b.bill_id).unwrap())
            .collect();
        let exported = crate::excel_export::export_vbgramg_bills_excel_bytes(&details).unwrap();
        assert!(exported.starts_with(b"PK"));

        let table = SheetTable::from_bytes(&exported, "VBGRAMG_Bills.xlsx").unwrap();
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.text(&table.rows[0], &["billnumber"]), "01000361122/26-27");
        assert_eq!(table.date(&table.rows[0], &["billdate"]).0, "28/10/2026");
        assert_eq!(table.text(&table.rows[1], &["billnumber"]), "01000495959");
        assert_eq!(table.text(&table.rows[1], &["status"]), "SUBMITTED");

        // Confirm exported Excel amounts contain no commas or rupee symbols
        let mut cal = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(&exported)).unwrap();
        let ws = cal.worksheet_range("BILL DATA").unwrap();
        for row in ws.rows().skip(1) {
            for col_idx in [8usize, 10usize] {
                if let Some(cell) = row.get(col_idx) {
                    let s = cell.to_string();
                    assert!(!s.contains('₹') && !s.contains(','), "Unexpected symbol in amount: {}", s);
                }
            }
        }

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn resolve_allotment_key_for_import(
    conn: &Connection,
    allot_ref: &str,
    hoa: &str,
    fy: &str,
) -> Result<String, String> {
    let trimmed = allot_ref.trim();
    if let Ok(exact) = conn.query_row::<String, _, _>(
        "SELECT allotment_key FROM allotments WHERE allotment_key = ?1",
        [trimmed],
        |r| r.get(0),
    ) {
        return Ok(exact);
    }

    let mut stmt = conn
        .prepare(
            "SELECT allotment_key FROM allotments
             WHERE wbifms_allotment_id = ?1 AND hoa_accounting = ?2 AND financial_year = ?3",
        )
        .map_err(|e| e.to_string())?;
    let matches: Vec<String> = stmt
        .query_map([trimmed, hoa, fy], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    match matches.len() {
        1 => Ok(matches.into_iter().next().unwrap()),
        0 => Err(format!(
            "allotment '{}' was not found for HOA {} ({}).",
            trimmed, hoa, fy
        )),
        n => Err(format!(
            "allotment '{}' matched {} allotments for HOA {} ({}); specify full allotment_key instead.",
            trimmed, n, hoa, fy
        )),
    }
}

pub fn sync_vbgramg_fto_excel(
    conn: &mut Connection,
    bytes: &[u8],
    filename: &str,
    default_fy: Option<&str>,
) -> Result<VbgramgFtoSyncSummary, String> {
    let table = SheetTable::from_bytes(bytes, filename)?;
    let mut warnings = Vec::new();
    let round2 = |v: f64| (v * 100.0).round() / 100.0;

    struct PendingSyncBill {
        bill_no: String,
        bill_date: String,
        bill_d: Option<NaiveDate>,
        sanction_no: String,
        sanction_date: String,
        sanc_d: Option<NaiveDate>,
        gp_name: String,
        hoa: String,
        bill_status: String,
        file_prep_status: String,
        bill_amount_col: f64,
        ftos: Vec<BillFtoInput>,
    }

    let mut grouped: BTreeMap<String, PendingSyncBill> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();

    for (idx, row) in table.rows.iter().enumerate() {
        let bill_no = table.text(row, &["billnumber", "billno"]);
        if bill_no.is_empty() {
            continue;
        }
        let (bill_date, bill_d) = table.date(row, &["billdate"]);
        let sanction_no = table.text(row, &["sanctionnumber", "sanctionno", "sanctionorderno"]);
        let (sanction_date, sanc_d) = table.date(row, &["sanctiondate"]);
        let gp_name = table.text(row, &["gpname", "gp"]);
        let hoa = sanitize_hoa(&table.text(row, &["hoa", "headofaccount", "hoaaccounting"]));
        let fto_no = table.text(row, &["ftonumber", "ftono"]);
        let fto_amount = table.amount(row, &["ftoamount", "amount", "amt"]);
        let bill_amount_col = table.amount(row, &["billamount"]);
        let raw_status = table.text(row, &["status", "billstatus"]);
        let raw_file_status = table.text(row, &["filepreparationstatus", "fileprepstatus", "filestatus"]);

        let bill_status = match normalize_bill_status(&raw_status) {
            Ok(s) => s,
            Err(_) => {
                warnings.push(format!(
                    "Row {} ({}): unrecognized status '{}', defaulting to Prepared.",
                    idx + 2,
                    bill_no,
                    raw_status
                ));
                "Prepared".to_string()
            }
        };
        let file_prep_status = match normalize_file_prep_status(&raw_file_status) {
            Ok(s) => s,
            Err(_) => {
                warnings.push(format!(
                    "Row {} ({}): unrecognized file prep status '{}', defaulting to Pending.",
                    idx + 2,
                    bill_no,
                    raw_file_status
                ));
                "Pending".to_string()
            }
        };

        if let Some(existing) = grouped.get_mut(&bill_no) {
            if existing.gp_name.is_empty() && !gp_name.is_empty() {
                existing.gp_name = gp_name;
            }
            if existing.hoa.is_empty() && !hoa.is_empty() {
                existing.hoa = hoa;
            }
            if existing.bill_amount_col <= 0.0 && bill_amount_col > 0.0 {
                existing.bill_amount_col = bill_amount_col;
            }
            if !fto_no.is_empty() || fto_amount > 0.0 {
                existing.ftos.push(BillFtoInput {
                    fto_no,
                    fto_amount: round2(fto_amount),
                    ..Default::default()
                });
            }
        } else {
            order.push(bill_no.clone());
            let mut ftos = Vec::new();
            if !fto_no.is_empty() || fto_amount > 0.0 {
                ftos.push(BillFtoInput {
                    fto_no,
                    fto_amount: round2(fto_amount),
                    ..Default::default()
                });
            }
            grouped.insert(
                bill_no.clone(),
                PendingSyncBill {
                    bill_no,
                    bill_date,
                    bill_d,
                    sanction_no,
                    sanction_date,
                    sanc_d,
                    gp_name,
                    hoa,
                    bill_status,
                    file_prep_status,
                    bill_amount_col: round2(bill_amount_col),
                    ftos,
                },
            );
        }
    }

    if grouped.is_empty() {
        return Err("No valid VB-G RAM-G bill rows found in the uploaded file.".into());
    }

    let filter_fy = default_fy
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "ALL");

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut matched_bills = 0usize;
    let mut added_bills = 0usize;
    let mut ftos_written = 0usize;
    let mut matched_bill_ids = HashSet::new();

    for key in order {
        let item = grouped.remove(&key).unwrap();
        let like_pattern = format!("{}/%", item.bill_no);

        let found_id: Option<(i64, String, String, String, String, String, String, String)> = {
            let sql = if filter_fy.is_some() {
                "SELECT bill_id, bill_type, vbgramg_bill_type, purpose_text, bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at
                 FROM bills
                 WHERE financial_year = ?1 AND (bill_no = ?2 OR bill_no LIKE ?3)
                 ORDER BY CASE WHEN bill_no = ?2 THEN 0 ELSE 1 END, bill_id ASC
                 LIMIT 1"
            } else {
                "SELECT bill_id, bill_type, vbgramg_bill_type, purpose_text, bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at
                 FROM bills
                 WHERE bill_no = ?1 OR bill_no LIKE ?2
                 ORDER BY CASE WHEN bill_no = ?1 THEN 0 ELSE 1 END, bill_id ASC
                 LIMIT 1"
            };
            let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
            let map_row = |r: &rusqlite::Row<'_>| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            };
            if let Some(fy) = filter_fy {
                stmt.query_row(rusqlite::params![fy, item.bill_no, like_pattern], map_row)
            } else {
                stmt.query_row(rusqlite::params![item.bill_no, like_pattern], map_row)
            }
            .ok()
        };

        if let Some((
            bill_id,
            cur_bill_type,
            cur_sub_type,
            cur_purpose,
            cur_bill_status,
            cur_file_status,
            cur_bill_ts,
            cur_file_ts,
        )) = found_id
        {
            matched_bill_ids.insert(bill_id);
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM bill_ftos WHERE bill_id = ?1", [bill_id])
                .map_err(|e| e.to_string())?;
            for fto in &item.ftos {
                tx.execute(
                    "INSERT INTO bill_ftos (bill_id, fto_no, fto_amount) VALUES (?1, ?2, ?3)",
                    rusqlite::params![bill_id, fto.fto_no, fto.fto_amount],
                )
                .map_err(|e| e.to_string())?;
                ftos_written += 1;
            }

            let next_bill_ts = if cur_bill_status != item.bill_status || cur_bill_ts.is_empty() {
                now_ts.clone()
            } else {
                cur_bill_ts
            };
            let next_file_ts = if cur_file_status != item.file_prep_status || cur_file_ts.is_empty() {
                now_ts.clone()
            } else {
                cur_file_ts
            };
            let next_sub_type = if cur_sub_type.is_empty() {
                "Wage Bill".to_string()
            } else {
                cur_sub_type
            };
            let next_purpose = if cur_purpose.trim().is_empty() {
                "VB-G RAM-G Wage Bill Payment".to_string()
            } else {
                cur_purpose
            };
            let next_bill_type = if cur_bill_type == "WBJIT_BILLS" {
                "MGNREGA".to_string()
            } else {
                cur_bill_type
            };

            tx.execute(
                "UPDATE bills SET
                    bill_type = ?1,
                    gp_name = ?2,
                    vbgramg_bill_type = ?3,
                    purpose_text = ?4,
                    bill_status = ?5,
                    file_prep_status = ?6,
                    bill_status_updated_at = ?7,
                    file_prep_status_updated_at = ?8
                 WHERE bill_id = ?9",
                rusqlite::params![
                    next_bill_type,
                    item.gp_name.trim(),
                    next_sub_type,
                    next_purpose,
                    item.bill_status,
                    item.file_prep_status,
                    next_bill_ts,
                    next_file_ts,
                    bill_id
                ],
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            matched_bills += 1;
        } else {
            let fto_sum: f64 = round2(item.ftos.iter().map(|f| f.fto_amount).sum());
            let total_amount = if fto_sum > 0.0 {
                fto_sum
            } else {
                item.bill_amount_col
            };
            if item.hoa.is_empty() || total_amount <= 0.0 {
                warnings.push(format!(
                    "Skipped missing bill '{}': missing HOA or total amount <= 0.",
                    item.bill_no
                ));
                continue;
            }
            let bdate = if item.bill_date.is_empty() {
                item.sanction_date.clone()
            } else {
                item.bill_date.clone()
            };
            let sdate = if item.sanction_date.is_empty() {
                bdate.clone()
            } else {
                item.sanction_date.clone()
            };
            let fy = if item.sanc_d.is_some() || item.bill_d.is_some() {
                infer_fy(item.sanc_d, item.bill_d, &item.bill_no)
            } else if let Some(dfy) = filter_fy {
                dfy.to_string()
            } else {
                infer_fy(None, None, &item.bill_no)
            };
            let gp_label = if item.gp_name.trim().is_empty() {
                "GRAM PANCHAYAT".to_string()
            } else if item.gp_name.trim().eq_ignore_ascii_case("Krishnagar-I BDO Office") {
                "Krishnagar-I BDO Office".to_string()
            } else {
                format!("{} GRAM PANCHAYAT", item.gp_name.trim().to_ascii_uppercase())
            };
            let purpose = "VB-G RAM-G Wage Bill Payment".to_string();
            let desc = format!("VB-G RAM-G WAGE BILL PAYMENT OF {}.", gp_label);
            let fto_count = item.ftos.len();
            let req = CreateBillRequest {
                bill_no: item.bill_no.clone(),
                bill_date: bdate,
                bill_type: "MGNREGA".to_string(),
                sanction_order_no: item.sanction_no,
                sanction_date: sdate,
                hoa_accounting: item.hoa,
                financial_year: fy,
                purpose_text: purpose,
                gp_name: item.gp_name.trim().to_string(),
                vbgramg_bill_type: "Wage Bill".to_string(),
                bill_status: item.bill_status,
                file_prep_status: item.file_prep_status,
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: desc,
                    amount: total_amount,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: item.ftos,
                allotment_charges: Vec::new(),
                ..Default::default()
            };
            match create_bill(conn, &req) {
                Ok(created) => {
                    matched_bill_ids.insert(created.bill_id);
                    added_bills += 1;
                    ftos_written += fto_count;
                }
                Err(err) => warnings.push(format!("Failed adding missing bill '{}': {}", item.bill_no, err)),
            }
        }
    }

    let total_mgnrega: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE bill_type = 'MGNREGA'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let unmatched_db_bills = (total_mgnrega as usize).saturating_sub(matched_bill_ids.len());

    Ok(VbgramgFtoSyncSummary {
        matched_bills,
        added_bills,
        ftos_written,
        unmatched_db_bills,
        warnings,
    })
}
