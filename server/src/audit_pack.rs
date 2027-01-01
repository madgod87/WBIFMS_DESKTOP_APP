//! One-click FY Audit Pack (.zip) generator with SHA-256 checksum manifest.

use crate::db;
use crate::excel_export::{
    export_bill_deductions_bytes, export_bill_register_bytes, export_closing_balance_bytes,
};
use crate::zip_bundle::build_zip_archive;
use rusqlite::{params, Connection};
use serde_json::json;
use sha2::{Digest, Sha256};

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn build_fy_audit_pack_zip(conn: &Connection, fy: &str) -> Result<(String, Vec<u8>), String> {
    let fy_trim = fy.trim();
    let fy_opt = if fy_trim.is_empty() || fy_trim.eq_ignore_ascii_case("ALL") {
        None
    } else {
        Some(fy_trim)
    };
    let fy_label_arg = fy_opt.unwrap_or("ALL");
    let label = fy_opt.unwrap_or("ALL_FY").replace('/', "-");
    let settings = db::get_settings(conn)?;

    let stats = db::get_dashboard_stats(conn, fy_label_arg)?;
    let closing = stats.hoa_balances;
    let bills = db::list_bills(conn, fy_opt)?;
    let deductions = db::report_bill_deductions(conn, fy_label_arg)?;
    let allotments = db::list_allotments(conn, fy_opt, None)?;

    let closing_xlsx =
        export_closing_balance_bytes(&crate::report_pdf::format_office_header_line(&settings), fy_label_arg, &closing, &allotments)?;
    let bills_xlsx = export_bill_register_bytes(&crate::report_pdf::format_office_header_line(&settings), fy_label_arg, &bills)?;
    let deductions_xlsx =
        export_bill_deductions_bytes(&crate::report_pdf::format_office_header_line(&settings), fy_label_arg, &deductions)?;

    // Allotment register CSV
    let mut allot_csv = String::from(
        "AllotmentKey,WBIFMS_ID,Type,FY,HOA,Date,MemoNo,Agency,Allotted,Withdrawal,Net,Billed,Remaining,Remarks,HasPDF\n",
    );
    for a in &allotments {
        allot_csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{},{}\n",
            csv_escape(&a.allotment_key),
            csv_escape(&a.wbifms_allotment_id),
            csv_escape(&a.allotment_type),
            csv_escape(&a.financial_year),
            csv_escape(&a.hoa_accounting),
            csv_escape(&a.allotment_date),
            csv_escape(&a.memo_no),
            csv_escape(&a.agency_name),
            a.allotted_amount,
            a.withdrawal,
            a.net_allotted,
            a.total_billed,
            a.remaining_balance,
            csv_escape(&a.remarks),
            if a.has_pdf { "YES" } else { "NO" }
        ));
    }

    // No-Expenditure HOAs CSV
    let mut zero_exp_csv = String::from(
        "HOA,FY,NetAllotted,TotalExpenditure,ClosingBalance\n",
    );
    for c in closing.iter().filter(|x| x.total_expenditure.abs() < 0.005 && x.total_net_allotted > 0.0) {
        zero_exp_csv.push_str(&format!(
            "{},{},{:.2},{:.2},{:.2}\n",
            csv_escape(&c.hoa_accounting),
            csv_escape(&c.financial_year),
            c.total_net_allotted,
            c.total_expenditure,
            c.closing_balance
        ));
    }

    // Audit History CSV
    let mut audit_csv = String::from("ID,BillID,BillNo,FY,Action,Actor,Summary,CreatedAt\n");
    let sql = if fy_opt.is_some() {
        "SELECT id, bill_id, bill_no, financial_year, action, actor, summary, created_at
         FROM bill_audit_history WHERE financial_year = ?1 ORDER BY id DESC"
    } else {
        "SELECT id, bill_id, bill_no, financial_year, action, actor, summary, created_at
         FROM bill_audit_history ORDER BY id DESC"
    };
    if let Ok(mut stmt) = conn.prepare(sql) {
        let mut handle_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<()> {
            let line = format!(
                "{},{},{},{},{},{},{},{}\n",
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                csv_escape(&r.get::<_, String>(2)?),
                csv_escape(&r.get::<_, String>(3)?),
                csv_escape(&r.get::<_, String>(4)?),
                csv_escape(&r.get::<_, String>(5)?),
                csv_escape(&r.get::<_, String>(6)?),
                csv_escape(&r.get::<_, String>(7)?),
            );
            audit_csv.push_str(&line);
            Ok(())
        };
        if let Some(f) = fy_opt {
            let _ = stmt
                .query_map(params![f], |r| handle_row(r))
                .map(|it| it.for_each(|_| {}));
        } else {
            let _ = stmt
                .query_map([], |r| handle_row(r))
                .map(|it| it.for_each(|_| {}));
        }
    }

    let allot_csv_bytes = allot_csv.into_bytes();
    let zero_exp_bytes = zero_exp_csv.into_bytes();
    let audit_csv_bytes = audit_csv.into_bytes();

    let raw_files: Vec<(&str, &[u8])> = vec![
        ("01_Closing_Balance.xlsx", &closing_xlsx),
        ("02_Bills_Register.xlsx", &bills_xlsx),
        ("03_Bill_Deductions.xlsx", &deductions_xlsx),
        ("04_Allotment_Register.csv", &allot_csv_bytes),
        ("05_No_Expenditure_HOAs.csv", &zero_exp_bytes),
        ("06_Bill_Audit_History.csv", &audit_csv_bytes),
    ];

    let manifest_files: Vec<serde_json::Value> = raw_files
        .iter()
        .map(|(name, bytes)| {
            json!({
                "filename": name,
                "size_bytes": bytes.len(),
                "sha256": sha256_hex(bytes)
            })
        })
        .collect();

    let manifest = json!({
        "generated_at": chrono::Local::now().to_rfc3339(),
        "financial_year": label,
        "office_name": settings.office_name,
        "ddo_code": settings.ddo_code,
        "counts": {
            "closing_balance_hoas": closing.len(),
            "allotments": allotments.len(),
            "bills": bills.len(),
            "deduction_rows": deductions.len(),
        },
        "files": manifest_files
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;

    let mut entries = raw_files;
    entries.push(("manifest.json", &manifest_bytes));

    let zip_bytes = build_zip_archive(&entries)?;
    let filename = format!("WBIFMS_Audit_Pack_{}_{}.zip", label, chrono::Local::now().format("%Y%m%d"));
    Ok((filename, zip_bytes))
}
