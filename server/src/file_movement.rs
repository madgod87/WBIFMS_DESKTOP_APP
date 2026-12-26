//! Builds a File Movement ZIP bundle for one or more selected bills:
//! For each bill folder `<SafeBillNo>/`:
//! - `01_Sanction_Order.pdf` (compiled via Typst when available)
//! - `02_Allotment_<AllotmentID>.pdf` for every linked allotment that has an attached order PDF

use crate::db;
use crate::sanction_pdf::{generate_sanction_order_pdf_bytes_with_templates, sanitize_windows_name};
use crate::zip_bundle::build_zip_archive;
use rusqlite::Connection;
use std::path::Path;

pub fn build_file_movement_zip(
    conn: &Connection,
    db_path: &Path,
    bill_ids: &[i64],
) -> Result<(String, Vec<u8>), String> {
    if bill_ids.is_empty() {
        return Err("Select at least one bill to export a File Movement ZIP.".into());
    }
    let settings = db::get_settings(conn)?;
    let templates: std::collections::HashMap<String, String> = db::list_bill_types(conn, true)
        .unwrap_or_default()
        .into_iter()
        .map(|bt| (bt.code, bt.template_source))
        .collect();

    let mut owned_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut index_txt = String::from("WBIFMS FILE MOVEMENT BUNDLE\n===========================\n\n");

    for &bill_id in bill_ids {
        let detail = db::get_bill_detail(conn, bill_id)?;
        let safe_bill = sanitize_windows_name(&detail.bill_no);
        let folder = format!("{}_{}", safe_bill, detail.bill_id);

        index_txt.push_str(&format!(
            "Bill: {} | Date: {} | HOA: {} | Gross: Rs. {:.2}\n",
            detail.bill_no, detail.bill_date, detail.hoa_accounting, detail.total_amount
        ));

        // 1. Sanction Order PDF (if Typst is available)
        match generate_sanction_order_pdf_bytes_with_templates(
            &detail,
            &settings,
            db_path,
            &templates,
        ) {
            Ok((Some(pdf_bytes), _res)) => {
                owned_entries.push((format!("{}/01_Sanction_Order.pdf", folder), pdf_bytes));
                index_txt.push_str("  - 01_Sanction_Order.pdf\n");
            }
            Ok((None, res)) => {
                let json_bytes = serde_json::to_vec_pretty(&detail).unwrap_or_default();
                owned_entries.push((format!("{}/01_Sanction_Data.json", folder), json_bytes));
                index_txt.push_str(&format!("  - 01_Sanction_Data.json ({})\n", res.message));
            }
            Err(err) => {
                let json_bytes = serde_json::to_vec_pretty(&detail).unwrap_or_default();
                owned_entries.push((format!("{}/01_Sanction_Data.json", folder), json_bytes));
                index_txt.push_str(&format!("  - 01_Sanction_Data.json (PDF skipped: {})\n", err));
            }
        }

        // 2. Linked Allotment PDFs
        let mut attached_idx = 2;
        for charge in &detail.allotment_charges {
            if let Ok((_orig_name, pdf_bytes)) =
                db::get_allotment_pdf_bytes(conn, db_path, &charge.allotment_key)
            {
                let safe_id = sanitize_windows_name(&charge.wbifms_allotment_id);
                let rel = format!(
                    "{}/{:02}_Allotment_{}.pdf",
                    folder, attached_idx, safe_id
                );
                owned_entries.push((rel.clone(), pdf_bytes));
                index_txt.push_str(&format!("  - {}\n", rel));
                attached_idx += 1;
            }
        }
        index_txt.push('\n');
    }

    owned_entries.push(("INDEX.txt".into(), index_txt.into_bytes()));
    let refs: Vec<(&str, &[u8])> = owned_entries
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_slice()))
        .collect();
    let zip_bytes = build_zip_archive(&refs)?;
    let filename = format!(
        "WBIFMS_File_Movement_{}_Bills_{}.zip",
        bill_ids.len(),
        chrono::Local::now().format("%Y%m%d")
    );
    Ok((filename, zip_bytes))
}
