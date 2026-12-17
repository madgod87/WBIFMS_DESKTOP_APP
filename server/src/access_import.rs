use crate::db::{current_audit_actor, get_bill_detail, insert_bill_audit_history};
use crate::models::AccessImportSummary;
use crate::pdf_parser::sanitize_hoa;
use chrono::{Datelike, NaiveDate};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
#[cfg(target_os = "windows")]
use std::process::Command;

/// Normalizes a column/header name by stripping non-alphanumeric chars and lowercasing.
fn norm_header(s: &str) -> String {
    s.trim_start_matches('\u{feff}')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Parses RFC-4180 CSV bytes (supports UTF-8 BOM, quoted fields, embedded commas/newlines, `""` escapes).
pub(crate) fn parse_csv_records(input: &str) -> Vec<Vec<String>> {
    let text = input.trim_start_matches('\u{feff}');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(ch);
            }
        } else {
            match ch {
                '"' => in_quotes = true,
                ',' => {
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                    if current_row.iter().any(|c| !c.is_empty()) {
                        rows.push(current_row);
                    }
                    current_row = Vec::new();
                }
                '\n' => {
                    current_row.push(current_field.trim().to_string());
                    current_field.clear();
                    if current_row.iter().any(|c| !c.is_empty()) {
                        rows.push(current_row);
                    }
                    current_row = Vec::new();
                }
                _ => current_field.push(ch),
            }
        }
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field.trim().to_string());
        if current_row.iter().any(|c| !c.is_empty()) {
            rows.push(current_row);
        }
    }

    rows
}

struct NormalizedTable {
    rows: Vec<HashMap<String, String>>,
}

impl NormalizedTable {
    fn from_csv_bytes(bytes: &[u8], label: &str) -> Result<Self, String> {
        let text = String::from_utf8_lossy(bytes);
        let mut parsed = parse_csv_records(&text);
        if parsed.is_empty() {
            return Err(format!("{} CSV file is empty.", label));
        }
        let header_row = parsed.remove(0);
        let norm_headers: Vec<String> = header_row.iter().map(|h| norm_header(h)).collect();
        let mut rows = Vec::with_capacity(parsed.len());
        for row in parsed {
            let mut map = HashMap::new();
            for (idx, key) in norm_headers.iter().enumerate() {
                if !key.is_empty() {
                    let val = row
                        .get(idx)
                        .map(|s| s.trim().to_string())
                        .unwrap_or_default();
                    map.insert(key.clone(), val);
                }
            }
            rows.push(map);
        }
        Ok(Self { rows })
    }

    fn from_json_value(val: Option<&Value>) -> Self {
        let mut rows = Vec::new();
        let items: Vec<&Value> = match val {
            Some(Value::Array(arr)) => arr.iter().collect(),
            Some(obj @ Value::Object(_)) => vec![obj],
            _ => Vec::new(),
        };
        for item in items {
            if let Some(obj) = item.as_object() {
                let mut map = HashMap::new();
                for (k, v) in obj {
                    let key = norm_header(k);
                    if key.is_empty() {
                        continue;
                    }
                    let s = match v {
                        Value::Null => String::new(),
                        Value::String(s) => s.trim().to_string(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        other => other.to_string(),
                    };
                    map.insert(key, s);
                }
                rows.push(map);
            }
        }
        Self { rows }
    }

    fn get<'a>(row: &'a HashMap<String, String>, candidates: &[&str]) -> &'a str {
        for cand in candidates {
            if let Some(val) = row.get(*cand) {
                return val.trim();
            }
        }
        ""
    }
}

/// Parses Access date strings like `11-08-2026`, `11/08/2026`, `2026-08-11 00:00:00`, `8/11/2026 12:00:00 AM`.
/// Returns `(formatted_dd_mm_yyyy, optional_naive_date)`.
pub(crate) fn parse_access_date(raw: &str) -> (String, Option<NaiveDate>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), None);
    }

    let date_part = trimmed.split_whitespace().next().unwrap_or(trimmed);

    if let Ok(d) = NaiveDate::parse_from_str(date_part, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(date_part, "%Y/%m/%d"))
    {
        return (d.format("%d/%m/%Y").to_string(), Some(d));
    }

    let parts: Vec<&str> = date_part.split(['/', '-']).collect();
    if parts.len() == 3 {
        if let (Ok(a), Ok(b), Ok(y_raw)) = (
            parts[0].parse::<u32>(),
            parts[1].parse::<u32>(),
            parts[2].parse::<i32>(),
        ) {
            let year = if parts[2].len() == 2 {
                2000 + y_raw
            } else {
                y_raw
            };
            let (day, month) = if b > 12 && a <= 12 { (b, a) } else { (a, b) };
            if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
                return (d.format("%d/%m/%Y").to_string(), Some(d));
            }
        }
    }

    if let Ok(d) = NaiveDate::parse_from_str(date_part, "%d-%b-%Y")
        .or_else(|_| NaiveDate::parse_from_str(date_part, "%d-%b-%y"))
    {
        return (d.format("%d/%m/%Y").to_string(), Some(d));
    }

    (date_part.to_string(), None)
}

fn fy_from_date(d: NaiveDate) -> String {
    let y = d.year();
    if d.month() >= 4 {
        format!("{}-{}", y, y + 1)
    } else {
        format!("{}-{}", y - 1, y)
    }
}

pub(crate) fn infer_fy(
    sanction_date: Option<NaiveDate>,
    bill_date: Option<NaiveDate>,
    bill_no: &str,
) -> String {
    if let Some(d) = sanction_date.or(bill_date) {
        return fy_from_date(d);
    }
    let re = Regex::new(r"(\d{2})\s*[-/]\s*(\d{2})\b").unwrap();
    if let Some(cap) = re.captures(bill_no) {
        if let (Ok(y1), Ok(y2)) = (cap[1].parse::<u32>(), cap[2].parse::<u32>()) {
            if y2 == (y1 + 1) % 100 {
                return format!("20{:02}-20{:02}", y1, y2);
            }
        }
    }
    let now = chrono::Local::now().date_naive();
    fy_from_date(now)
}

fn parse_currency(raw: &str) -> f64 {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let val = cleaned.parse::<f64>().unwrap_or(0.0);
    (val * 100.0).round() / 100.0
}

struct ParsedBen {
    name: String,
    amount: f64,
    grn: String,
    challan_no: String,
    challan_date: String,
}

fn import_normalized_tables(
    conn: &mut Connection,
    hoa_tbl: Option<NormalizedTable>,
    bills_tbl: NormalizedTable,
    ben_tbl: NormalizedTable,
) -> Result<AccessImportSummary, String> {
    let mut warnings = Vec::new();
    let mut hoas_added = 0usize;
    let mut bills_inserted = 0usize;
    let mut bills_updated = 0usize;
    let mut beneficiaries_inserted = 0usize;

    let mut ben_by_bill: BTreeMap<(String, String), Vec<ParsedBen>> = BTreeMap::new();
    for (idx, row) in ben_tbl.rows.iter().enumerate() {
        let bill_no = NormalizedTable::get(row, &["billno", "billnumber"]).to_string();
        let name = NormalizedTable::get(
            row,
            &["beneficiaryname", "payee", "description", "agencyname"],
        )
        .to_string();
        if bill_no.is_empty() || name.is_empty() {
            warnings.push(format!(
                "tblBeneficiaries row {} skipped (missing BillNo or BeneficiaryName).",
                idx + 1
            ));
            continue;
        }
        let amount = parse_currency(NormalizedTable::get(row, &["amount", "amt"]));
        let grn = NormalizedTable::get(row, &["grnnumber", "grnno", "grn"]).to_string();
        let challan_no = NormalizedTable::get(row, &["challanno", "challan"]).to_string();
        let (challan_date, _) = parse_access_date(NormalizedTable::get(row, &["challandate"]));

        let fy = NormalizedTable::get(row, &["financialyear", "fy"]).to_string();
        let fy_key = if fy.len() >= 7 { fy } else { String::new() };
        ben_by_bill
            .entry((bill_no, fy_key))
            .or_default()
            .push(ParsedBen {
                name,
                amount,
                grn,
                challan_no,
                challan_date,
            });
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;

    if let Some(htbl) = hoa_tbl {
        for row in &htbl.rows {
            let raw_hoa = NormalizedTable::get(row, &["hoaaccounting", "hoa", "headofaccount"]);
            let acc = sanitize_hoa(raw_hoa);
            if acc.is_empty() {
                continue;
            }
            let wb_raw = NormalizedTable::get(row, &["hoawbifmsraw"]);
            let desc = NormalizedTable::get(row, &["description", "hoadescription"]);
            let inserted = tx
                .execute(
                    "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                     VALUES (?1, ?2, ?3)",
                    params![acc, if wb_raw.is_empty() { &acc } else { wb_raw }, desc],
                )
                .map_err(|e| format!("Failed inserting HOA '{}': {}", acc, e))?;
            hoas_added += inserted;
        }
    }

    let mut imported_bill_keys = HashSet::new();
    let mut bill_no_counts = HashMap::<String, usize>::new();
    for row in &bills_tbl.rows {
        let bill_no = NormalizedTable::get(row, &["billno", "billnumber"]);
        if !bill_no.is_empty() {
            *bill_no_counts.entry(bill_no.to_string()).or_default() += 1;
        }
    }

    for (idx, row) in bills_tbl.rows.iter().enumerate() {
        let bill_no = NormalizedTable::get(row, &["billno", "billnumber"]).to_string();
        let raw_hoa = NormalizedTable::get(row, &["headofaccount", "hoaaccounting", "hoa"]);
        let hoa = sanitize_hoa(raw_hoa);

        if bill_no.is_empty() || hoa.is_empty() {
            warnings.push(format!(
                "tblBills row {} skipped (missing BillNo or HeadOfAccount).",
                idx + 1
            ));
            continue;
        }

        hoas_added += tx
            .execute(
                "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                 VALUES (?1, ?2, '')",
                params![hoa, hoa],
            )
            .map_err(|e| format!("HOA master insert failed for '{}': {}", hoa, e))?;

        let (bill_date_fmt, bill_date_parsed) =
            parse_access_date(NormalizedTable::get(row, &["billdate"]));
        let (sanction_date_fmt, sanction_date_parsed) =
            parse_access_date(NormalizedTable::get(row, &["sanctiondate"]));
        let final_bill_date = if bill_date_fmt.is_empty() {
            sanction_date_fmt.clone()
        } else {
            bill_date_fmt
        };
        let final_sanction_date = if sanction_date_fmt.is_empty() {
            final_bill_date.clone()
        } else {
            sanction_date_fmt
        };

        let sanction_order_no =
            NormalizedTable::get(row, &["sanctionorderno", "memono", "sanctionno"]).to_string();
        let raw_bill_type = NormalizedTable::get(row, &["billtype"]);
        let raw_purpose = NormalizedTable::get(row, &["purposetext", "purpose"]);

        let fy_raw = NormalizedTable::get(row, &["financialyear", "fy"]);
        let fy = if !fy_raw.is_empty() && fy_raw.len() >= 7 {
            fy_raw.to_string()
        } else {
            infer_fy(sanction_date_parsed, bill_date_parsed, &bill_no)
        };

        imported_bill_keys.insert((bill_no.clone(), fy.clone()));
        let bens = ben_by_bill.get(&(bill_no.clone(), fy.clone())).or_else(|| {
            if bill_no_counts.get(&bill_no).copied().unwrap_or_default() == 1 {
                ben_by_bill.get(&(bill_no.clone(), String::new()))
            } else {
                None
            }
        });
        if bill_no_counts.get(&bill_no).copied().unwrap_or_default() > 1
            && ben_by_bill.contains_key(&(bill_no.clone(), String::new()))
        {
            warnings.push(format!(
                "Beneficiaries for BillNo '{}' were not assigned because the bill number occurs in multiple financial years and beneficiary rows have no financial year.",
                bill_no
            ));
        }
        let has_emd_details = bens
            .map(|list| {
                list.iter()
                    .any(|b| !b.grn.is_empty() || !b.challan_no.is_empty())
            })
            .unwrap_or(false);
        let has_pba_prefix = bens
            .map(|list| {
                list.iter()
                    .any(|b| b.name.to_ascii_uppercase().contains("PBA BENEFICIARY"))
            })
            .unwrap_or(false);

        let bt_upper = raw_bill_type.to_ascii_uppercase();
        let bill_type = if bt_upper.contains("WBJIT") {
            "WBJIT_BILLS"
        } else if bt_upper == "EMD"
            || bt_upper.contains("EMD")
            || (bt_upper.contains("REFUND") && has_emd_details)
        {
            "EMD"
        } else if bt_upper == "BENEFICIARY" || has_pba_prefix {
            "BENEFICIARY"
        } else {
            "STANDARD"
        };

        let exists: Option<i64> = tx
            .query_row(
                "SELECT bill_id FROM bills WHERE bill_no = ?1 AND financial_year = ?2",
                params![bill_no, fy],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let before_detail = exists
            .map(|bill_id| get_bill_detail(&tx, bill_id))
            .transpose()?;

        tx.execute(
            "INSERT INTO bills (
                bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                hoa_accounting, financial_year, purpose_text
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(bill_no, financial_year) DO UPDATE SET
                bill_date = excluded.bill_date,
                bill_type = excluded.bill_type,
                sanction_order_no = excluded.sanction_order_no,
                sanction_date = excluded.sanction_date,
                hoa_accounting = excluded.hoa_accounting,
                purpose_text = excluded.purpose_text",
            params![
                bill_no,
                final_bill_date,
                bill_type,
                sanction_order_no,
                final_sanction_date,
                hoa,
                fy,
                raw_purpose
            ],
        )
        .map_err(|e| format!("Failed saving bill '{}': {}", bill_no, e))?;
        let bill_id: i64 = tx
            .query_row(
                "SELECT bill_id FROM bills WHERE bill_no = ?1 AND financial_year = ?2",
                params![bill_no, fy],
                |r| r.get(0),
            )
            .map_err(|e| format!("Failed retrieving imported bill '{}': {}", bill_no, e))?;

        if exists.is_some() {
            bills_updated += 1;
        } else {
            bills_inserted += 1;
        }

        if let Some(ben_list) = bens {
            tx.execute(
                "DELETE FROM beneficiaries WHERE bill_id = ?1",
                params![bill_id],
            )
            .map_err(|e| e.to_string())?;
            for b in ben_list {
                tx.execute(
                    "INSERT INTO beneficiaries (
                        bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        bill_id,
                        bill_no,
                        b.name,
                        b.amount,
                        b.grn,
                        b.challan_no,
                        b.challan_date
                    ],
                )
                .map_err(|e| format!("Failed inserting beneficiary for '{}': {}", bill_no, e))?;
                beneficiaries_inserted += 1;
            }
        }

        let after_detail = get_bill_detail(&tx, bill_id)?;
        let action = match before_detail.as_ref() {
            None => "bill_created",
            Some(before) if before.bill_type != after_detail.bill_type => "bill_type_reassigned",
            Some(_) => "bill_import_updated",
        };
        insert_bill_audit_history(
            &tx,
            action,
            current_audit_actor(),
            before_detail.as_ref(),
            Some(&after_detail),
        )?;
    }

    for (orphan_bill, orphan_fy) in ben_by_bill.keys() {
        if !imported_bill_keys.contains(&(orphan_bill.clone(), orphan_fy.clone()))
            && !imported_bill_keys
                .iter()
                .any(|(bill_no, _)| bill_no == orphan_bill)
        {
            warnings.push(format!(
                "Beneficiaries for BillNo '{}' were skipped because that bill number was not found in tblBills.",
                orphan_bill,
            ));
        }
    }

    tx.commit().map_err(|e| e.to_string())?;

    Ok(AccessImportSummary {
        hoas_added,
        bills_inserted,
        bills_updated,
        beneficiaries_inserted,
        warnings,
    })
}

pub fn import_access_csvs(
    conn: &mut Connection,
    hoa_csv: Option<&[u8]>,
    bills_csv: &[u8],
    beneficiaries_csv: &[u8],
) -> Result<AccessImportSummary, String> {
    let bills_tbl = NormalizedTable::from_csv_bytes(bills_csv, "tblBills")?;
    let ben_tbl = NormalizedTable::from_csv_bytes(beneficiaries_csv, "tblBeneficiaries")?;
    let hoa_tbl = match hoa_csv {
        Some(bytes) if !bytes.is_empty() => Some(NormalizedTable::from_csv_bytes(bytes, "tblHOA")?),
        _ => None,
    };
    import_normalized_tables(conn, hoa_tbl, bills_tbl, ben_tbl)
}

#[cfg(target_os = "windows")]
fn extract_accdb_via_odbc(accdb_path: &Path) -> Result<Value, String> {
    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let ps_path = std::env::temp_dir().join(format!("wbifms_read_access_{}.ps1", stamp));
    let json_path = std::env::temp_dir().join(format!("wbifms_access_dump_{}.json", stamp));

    let ps_script = r#"
param(
    [Parameter(Mandatory=$true)][string]$DbPath,
    [Parameter(Mandatory=$true)][string]$OutJson
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Data

function Read-AccessTable($conn, [string]$tableName, [bool]$optional) {
    $cmd = $conn.CreateCommand()
    $cmd.CommandText = "SELECT * FROM [$tableName]"
    try {
        $reader = $cmd.ExecuteReader()
    } catch {
        if ($optional) { return @() }
        throw "Could not read table '$tableName': $($_.Exception.Message)"
    }
    $rows = New-Object System.Collections.Generic.List[object]
    try {
        $fieldCount = $reader.FieldCount
        while ($reader.Read()) {
            $obj = [ordered]@{}
            for ($i = 0; $i -lt $fieldCount; $i++) {
                $name = $reader.GetName($i)
                $val = $reader.GetValue($i)
                if ($val -is [System.DBNull] -or $null -eq $val) {
                    $obj[$name] = ""
                } elseif ($val -is [DateTime]) {
                    $obj[$name] = $val.ToString("yyyy-MM-dd")
                } else {
                    $obj[$name] = [string]$val
                }
            }
            $rows.Add([pscustomobject]$obj)
        }
    } finally {
        $reader.Close()
    }
    return $rows.ToArray()
}

$drivers = @(
    "Driver={Microsoft Access Driver (*.mdb, *.accdb)};Dbq=$DbPath;ReadOnly=1;",
    "Driver={Microsoft Access Driver (*.mdb)};Dbq=$DbPath;ReadOnly=1;"
)
$conn = $null
$lastErr = ""
foreach ($cs in $drivers) {
    try {
        $c = New-Object System.Data.Odbc.OdbcConnection($cs)
        $c.Open()
        $conn = $c
        break
    } catch {
        $lastErr = $_.Exception.Message
    }
}
if ($null -eq $conn) {
    throw "Unable to open Access file via ODBC ($lastErr)"
}

try {
    $hoa = Read-AccessTable $conn "tblHOA" $true
    $bills = Read-AccessTable $conn "tblBills" $false
    $bens = Read-AccessTable $conn "tblBeneficiaries" $false
    $payload = [ordered]@{
        tblHOA = @($hoa)
        tblBills = @($bills)
        tblBeneficiaries = @($bens)
    }
    $json = $payload | ConvertTo-Json -Depth 4 -Compress
    [System.IO.File]::WriteAllText($OutJson, $json, [System.Text.UTF8Encoding]::new($false))
} finally {
    $conn.Close()
}
"#;

    std::fs::write(&ps_path, ps_script)
        .map_err(|e| format!("Failed staging PowerShell Access helper: {}", e))?;

    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let ps_candidates = [
        Path::new(&win_dir).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"),
        Path::new(&win_dir).join("SysWOW64\\WindowsPowerShell\\v1.0\\powershell.exe"),
    ];

    let mut last_err = String::new();
    let mut succeeded = false;

    for ps_exe in ps_candidates {
        if !ps_exe.exists() {
            continue;
        }
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let out = Command::new(&ps_exe)
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                &ps_path.display().to_string(),
                "-DbPath",
                &accdb_path.display().to_string(),
                "-OutJson",
                &json_path.display().to_string(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        match out {
            Ok(o) if o.status.success() && json_path.exists() => {
                succeeded = true;
                break;
            }
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
                last_err = if !stderr.is_empty() { stderr } else { stdout };
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    let _ = std::fs::remove_file(&ps_path);
    if !succeeded {
        let _ = std::fs::remove_file(&json_path);
        return Err(format!(
            "Failed reading MS Access database directly: {}. (If MS Access ODBC driver is missing, use the CSV export option below.)",
            last_err
        ));
    }

    let json_text = std::fs::read_to_string(&json_path)
        .map_err(|e| format!("Failed reading extracted Access JSON: {}", e));
    let _ = std::fs::remove_file(&json_path);

    let json_str = json_text?;
    serde_json::from_str::<Value>(&json_str)
        .map_err(|e| format!("Failed parsing extracted Access JSON: {}", e))
}

#[cfg(not(target_os = "windows"))]
fn extract_accdb_via_odbc(_accdb_path: &Path) -> Result<Value, String> {
    Err("Direct .accdb/.mdb reading uses Windows Microsoft Access ODBC drivers. On Linux/macOS, please export tblBills, tblBeneficiaries, and tblHOA to CSV and use the CSV import option.".to_string())
}

pub fn import_access_file(
    conn: &mut Connection,
    accdb_path: &Path,
) -> Result<AccessImportSummary, String> {
    if !accdb_path.exists() {
        return Err(format!("Access file not found: {}", accdb_path.display()));
    }
    let dump = extract_accdb_via_odbc(accdb_path)?;
    let hoa_tbl = NormalizedTable::from_json_value(dump.get("tblHOA"));
    let bills_tbl = NormalizedTable::from_json_value(dump.get("tblBills"));
    let ben_tbl = NormalizedTable::from_json_value(dump.get("tblBeneficiaries"));

    if bills_tbl.rows.is_empty() {
        return Err("No rows found in 'tblBills' inside the Access database.".to_string());
    }

    import_normalized_tables(conn, Some(hoa_tbl), bills_tbl, ben_tbl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{list_bills, open_and_init_db};

    #[test]
    fn test_import_access_csvs_with_real_access_headers() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_access_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let hoa_csv = b"HOA_Accounting\n40-2216-03-002-001-35-00-V\n00-8443-00-103-00-001-0-23-00\n38-4225-04-277-021-53-00-V\n";
        let bills_csv = b"BillNo,BillDate,BillType,SanctionOrderNo,SanctionDate,HeadOfAccount\n\
158-PBA/KGR-I/26-27,8/11/2026 0:00:00,OTHER BILL,4693,11-08-2026,40-2216-03-002-001-35-00-V\n\
114/26-27,05/08/2026,EMD BILL,4558,05/08/2026,00-8443-00-103-00-001-0-23-00\n\
01000252438/26-27,2026-08-04 00:00:00,SD BILL,4546,2026-08-04 00:00:00,38-4225-04-277-021-53-00-V\n\
WBJIT-901/26-27,2026-08-05 00:00:00,WBJIT BILL,4547,2026-08-05 00:00:00,38-4225-04-277-021-53-00-V\n";
        let ben_csv =
            b"BeneficiaryID,BillNo,BeneficiaryName,Amount,GRN_Number,ChallanNo,ChallanDate\n\
1,158-PBA/KGR-I/26-27,PBA BENEFICIARY ID- WB120380903 NAME- SURENDRA NATHMANDAL,\"60,000.00\",,,\n\
2,114/26-27,AMIT NATH,3885.00,192026270160423054,8443114167,29-07-2026\n\
3,01000252438/26-27,SD AND CESS TRANSFER TO HOLDING A/C,10826.00,,,\n\
4,WBJIT-901/26-27,WBJIT TRANSFER,2500.00,,,\n";

        let summary = import_access_csvs(&mut conn, Some(hoa_csv), bills_csv, ben_csv).unwrap();
        assert_eq!(summary.hoas_added, 3);
        assert_eq!(summary.bills_inserted, 4);
        assert_eq!(summary.beneficiaries_inserted, 4);

        let bills = list_bills(&conn, Some("2026-2027")).unwrap();
        assert_eq!(bills.len(), 4);
        assert!(bills
            .iter()
            .any(|b| b.bill_no == "114/26-27" && b.bill_type == "EMD"));
        assert!(bills
            .iter()
            .any(|b| b.bill_no == "158-PBA/KGR-I/26-27" && b.bill_type == "BENEFICIARY"));
        assert!(bills
            .iter()
            .any(|b| b.bill_no == "01000252438/26-27" && b.bill_type == "STANDARD"));
        assert!(bills
            .iter()
            .any(|b| b.bill_no == "WBJIT-901/26-27" && b.bill_type == "WBJIT_BILLS"));

        let summary2 = import_access_csvs(&mut conn, Some(hoa_csv), bills_csv, ben_csv).unwrap();
        assert_eq!(summary2.bills_updated, 4);
        assert_eq!(summary2.bills_inserted, 0);
        let bills2 = list_bills(&conn, Some("2026-2027")).unwrap();
        assert_eq!(
            bills2
                .iter()
                .find(|b| b.bill_no == "114/26-27")
                .unwrap()
                .beneficiary_count,
            1
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_import_normalized_json_from_odbc_payload() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_access_json_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let payload = serde_json::json!({
            "tblHOA": [{"HOA_Accounting": "38-4225-04-277-021-53-00-V"}],
            "tblBills": {
                "BillNo": "01000252438/26-27",
                "BillDate": "2026-08-04",
                "BillType": "SD BILL",
                "SanctionOrderNo": "4546",
                "SanctionDate": "2026-08-04",
                "HeadOfAccount": "38-4225-04-277-021-53-00-V"
            },
            "tblBeneficiaries": {
                "BeneficiaryID": 1,
                "BillNo": "01000252438/26-27",
                "BeneficiaryName": "SD AND CESS TRANSFER TO HOLDING A/C",
                "Amount": 10826.0,
                "GRN_Number": "",
                "ChallanNo": "",
                "ChallanDate": ""
            }
        });

        let hoa_tbl = NormalizedTable::from_json_value(payload.get("tblHOA"));
        let bills_tbl = NormalizedTable::from_json_value(payload.get("tblBills"));
        let ben_tbl = NormalizedTable::from_json_value(payload.get("tblBeneficiaries"));
        let summary =
            import_normalized_tables(&mut conn, Some(hoa_tbl), bills_tbl, ben_tbl).unwrap();
        assert_eq!(summary.bills_inserted, 1);
        assert_eq!(summary.beneficiaries_inserted, 1);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
