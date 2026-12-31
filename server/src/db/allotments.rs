use super::*;

pub fn upsert_parsed_allotments(
    conn: &mut Connection,
    records: &[ParsedAllotmentRow],
    warnings: Vec<String>,
) -> Result<AllotmentImportSummary, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let mut inserted_count = 0usize;
    let mut updated_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut new_allotments = Vec::new();

    for rec in records {
        let accounting = sanitize_hoa(&rec.hoa_accounting);
        let raw_hoa = if rec.hoa_wbifms_raw.trim().is_empty() {
            accounting.clone()
        } else {
            rec.hoa_wbifms_raw.trim().to_string()
        };

        // Ensure HOA exists in hoa_master before inserting allotment FK
        tx.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
             VALUES (?1, ?2, '')",
            params![accounting, raw_hoa],
        )
        .map_err(|e| format!("HOA master insert failed for {}: {}", accounting, e))?;

        // Check existing allotment to track New vs Updated vs Unchanged
        let existing: Option<(f64, f64, String, String)> = tx
            .query_row(
                "SELECT allotted_amount, withdrawal, memo_no, allotment_date
                 FROM allotments WHERE allotment_key = ?1",
                params![rec.allotment_key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        match existing {
            None => {
                let allot_type = normalize_allotment_type(&rec.allotment_type)?;
                tx.execute(
                    "INSERT INTO allotments (
                        allotment_key, wbifms_allotment_id, hoa_accounting,
                        financial_year, allotment_date, memo_no, agency_name, remarks,
                        allotment_type, allotted_amount, withdrawal
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        rec.allotment_key,
                        rec.wbifms_allotment_id,
                        accounting,
                        rec.financial_year,
                        rec.allotment_date,
                        rec.memo_no,
                        rec.agency_name,
                        rec.remarks.trim(),
                        allot_type,
                        rec.allotted_amount,
                        rec.withdrawal
                    ],
                )
                .map_err(|e| format!("Failed inserting allotment {}: {}", rec.allotment_key, e))?;
                inserted_count += 1;
                new_allotments.push(rec.clone());
            }
            Some((old_amt, old_wd, old_memo, old_date)) => {
                let same_amt = ((old_amt - rec.allotted_amount).abs() * 100.0).round() == 0.0;
                let same_wd = ((old_wd - rec.withdrawal).abs() * 100.0).round() == 0.0;
                if same_amt && same_wd && old_memo == rec.memo_no && old_date == rec.allotment_date
                {
                    unchanged_count += 1;
                } else {
                    tx.execute(
                        "UPDATE allotments
                         SET allotted_amount = ?1,
                             withdrawal = ?2,
                             memo_no = ?3,
                             allotment_date = ?4,
                             financial_year = ?5,
                             agency_name = CASE WHEN ?6 != '' THEN ?6 ELSE agency_name END,
                             imported_at = datetime('now', 'localtime')
                         WHERE allotment_key = ?7",
                        params![
                            rec.allotted_amount,
                            rec.withdrawal,
                            rec.memo_no,
                            rec.allotment_date,
                            rec.financial_year,
                            rec.agency_name,
                            rec.allotment_key
                        ],
                    )
                    .map_err(|e| {
                        format!("Failed updating allotment {}: {}", rec.allotment_key, e)
                    })?;
                    updated_count += 1;
                }
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;

    Ok(AllotmentImportSummary {
        inserted_count,
        updated_count,
        unchanged_count,
        total_parsed: records.len(),
        new_allotments,
        warnings,
    })
}

/// Inserts only NEW sanctions/allotments (used by daily WBJIT Excel uploads so existing sanctions are never overwritten or duplicated).
pub fn insert_new_allotments_only(
    conn: &mut Connection,
    records: &[ParsedAllotmentRow],
    warnings: Vec<String>,
) -> Result<AllotmentImportSummary, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let mut inserted_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut new_allotments = Vec::new();

    for rec in records {
        let accounting = sanitize_hoa(&rec.hoa_accounting);
        let raw_hoa = if rec.hoa_wbifms_raw.trim().is_empty() {
            accounting.clone()
        } else {
            rec.hoa_wbifms_raw.trim().to_string()
        };

        tx.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
             VALUES (?1, ?2, '')",
            params![accounting, raw_hoa],
        )
        .map_err(|e| format!("HOA master insert failed for {}: {}", accounting, e))?;

        let exists: Option<String> = tx
            .query_row(
                "SELECT allotment_key FROM allotments WHERE allotment_key = ?1",
                params![rec.allotment_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        if exists.is_some() {
            unchanged_count += 1;
            continue;
        }

        let allot_type = normalize_allotment_type(&rec.allotment_type)?;
        tx.execute(
            "INSERT INTO allotments (
                allotment_key, wbifms_allotment_id, hoa_accounting,
                financial_year, allotment_date, memo_no, agency_name, remarks,
                allotment_type, allotted_amount, withdrawal
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                rec.allotment_key,
                rec.wbifms_allotment_id,
                accounting,
                rec.financial_year,
                rec.allotment_date,
                rec.memo_no,
                rec.agency_name,
                rec.remarks.trim(),
                allot_type,
                rec.allotted_amount,
                rec.withdrawal
            ],
        )
        .map_err(|e| {
            format!(
                "Failed inserting WBJIT allotment {}: {}",
                rec.allotment_key, e
            )
        })?;
        inserted_count += 1;
        new_allotments.push(rec.clone());
    }

    tx.commit().map_err(|e| e.to_string())?;

    Ok(AllotmentImportSummary {
        inserted_count,
        updated_count: 0,
        unchanged_count,
        total_parsed: records.len(),
        new_allotments,
        warnings,
    })
}

pub fn add_manual_allotment(
    conn: &mut Connection,
    input: &ManualAllotmentInput,
) -> Result<AllotmentRecord, String> {
    let accounting = sanitize_hoa(&input.hoa_raw_or_accounting);
    if accounting.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    let id = input.wbifms_allotment_id.trim();
    if id.is_empty() {
        return Err("WBIFMS Allotment / Sanction ID is required.".to_string());
    }
    let key = format!("{}|{}", accounting, id);
    let allot_type = normalize_allotment_type(&input.allotment_type)?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(hoa_accounting) DO UPDATE SET
            description = CASE WHEN excluded.description != '' THEN excluded.description ELSE hoa_master.description END",
        params![
            accounting,
            input.hoa_raw_or_accounting.trim(),
            input.hoa_description.as_deref().unwrap_or("").trim()
        ],
    )
    .map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO allotments (
            allotment_key, wbifms_allotment_id, hoa_accounting,
            financial_year, allotment_date, memo_no, agency_name, remarks,
            allotment_type, allotted_amount, withdrawal
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(allotment_key) DO UPDATE SET
            financial_year = excluded.financial_year,
            allotment_date = excluded.allotment_date,
            memo_no = excluded.memo_no,
            agency_name = CASE WHEN excluded.agency_name != '' THEN excluded.agency_name ELSE allotments.agency_name END,
            remarks = CASE WHEN excluded.remarks != '' THEN excluded.remarks ELSE allotments.remarks END,
            allotment_type = CASE WHEN excluded.allotment_type != '' THEN excluded.allotment_type ELSE allotments.allotment_type END,
            allotted_amount = excluded.allotted_amount,
            withdrawal = excluded.withdrawal,
            imported_at = datetime('now', 'localtime')",
        params![
            key,
            id,
            accounting,
            input.financial_year.trim(),
            input.allotment_date.trim(),
            input.memo_no.trim(),
            input.agency_name.trim(),
            input.remarks.trim(),
            allot_type,
            input.allotted_amount,
            input.withdrawal
        ],
    )
    .map_err(|e| format!("Failed saving allotment: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    let saved = get_allotment_by_key(conn, &key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &saved.allotment_key,
        &saved.wbifms_allotment_id,
        "MANUAL_UPSERT",
        &format!("Saved manual allotment ₹{:.2} ({})", saved.allotted_amount, saved.hoa_accounting),
        None,
        serde_json::to_string(&saved).ok(),
    );
    Ok(saved)
}

pub(super) fn get_allotment_by_key(conn: &Connection, key: &str) -> Result<AllotmentRecord, String> {
    conn.query_row(
        "SELECT v.allotment_key, v.wbifms_allotment_id, v.hoa_accounting, v.hoa_description,
                v.financial_year, v.allotment_date, v.memo_no, v.agency_name, v.remarks,
                v.allotment_type, v.allotted_amount, v.withdrawal, v.net_allotted, v.total_billed,
                v.remaining_balance, v.imported_at,
                COALESCE(p.original_filename, ''), COALESCE(p.size_bytes, 0),
                COALESCE(p.uploaded_at, '')
         FROM v_allotment_balances v
         LEFT JOIN allotment_pdfs p ON p.allotment_key = v.allotment_key
         WHERE v.allotment_key = ?1",
        params![key],
        |row| {
            let pdf_filename: String = row.get(16)?;
            Ok(AllotmentRecord {
                allotment_key: row.get(0)?,
                wbifms_allotment_id: row.get(1)?,
                hoa_accounting: row.get(2)?,
                hoa_description: row.get(3)?,
                financial_year: row.get(4)?,
                allotment_date: row.get(5)?,
                memo_no: row.get(6)?,
                agency_name: row.get(7)?,
                remarks: row.get(8)?,
                allotment_type: row.get(9)?,
                allotted_amount: row.get(10)?,
                withdrawal: row.get(11)?,
                net_allotted: row.get(12)?,
                total_billed: row.get(13)?,
                remaining_balance: row.get(14)?,
                imported_at: row.get(15)?,
                has_pdf: !pdf_filename.is_empty(),
                pdf_filename,
                pdf_size_bytes: row.get(17)?,
                pdf_uploaded_at: row.get(18)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn allotment_pdfs_dir(db_path: &Path) -> std::path::PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("allotment_pdfs")
}

fn sanitize_allotment_pdf_filename(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 8);
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("allotment");
    }
    format!("{}.pdf", out)
}

pub fn save_allotment_pdf(
    conn: &mut Connection,
    db_path: &Path,
    allotment_key: &str,
    original_filename: &str,
    bytes: &[u8],
) -> Result<AllotmentRecord, String> {
    let key = allotment_key.trim();
    if key.is_empty() {
        return Err("Allotment key is required.".into());
    }
    if !bytes.starts_with(b"%PDF") {
        return Err("Uploaded file is not a valid PDF document (%PDF header missing).".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM allotments WHERE allotment_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists == 0 {
        return Err(format!("Allotment '{}' does not exist.", key));
    }

    let dir = allotment_pdfs_dir(db_path);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed creating allotment PDFs folder: {}", e))?;

    let prev_stored: Option<String> = conn
        .query_row(
            "SELECT stored_filename FROM allotment_pdfs WHERE allotment_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(old_name) = prev_stored {
        let old_path = dir.join(old_name);
        if old_path.is_file() {
            let _ = std::fs::remove_file(old_path);
        }
    }

    let stored_filename = sanitize_allotment_pdf_filename(key);
    let dest = dir.join(&stored_filename);
    std::fs::write(&dest, bytes)
        .map_err(|e| format!("Failed saving PDF '{}': {}", dest.display(), e))?;

    let orig = if original_filename.trim().is_empty() {
        stored_filename.clone()
    } else {
        original_filename.trim().to_string()
    };
    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    conn.execute(
        "INSERT INTO allotment_pdfs (allotment_key, original_filename, stored_filename, size_bytes, uploaded_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(allotment_key) DO UPDATE SET
            original_filename = excluded.original_filename,
            stored_filename = excluded.stored_filename,
            size_bytes = excluded.size_bytes,
            uploaded_at = excluded.uploaded_at",
        params![key, orig, stored_filename, bytes.len() as i64, now_ts],
    )
    .map_err(|e| format!("Failed recording allotment PDF metadata: {}", e))?;

    let saved = get_allotment_by_key(conn, key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &saved.allotment_key,
        &saved.wbifms_allotment_id,
        "PDF_ATTACHED",
        &format!("Attached PDF '{}'", orig),
        None,
        serde_json::to_string(&saved).ok(),
    );
    Ok(saved)
}

pub fn get_allotment_pdf_bytes(
    conn: &Connection,
    db_path: &Path,
    allotment_key: &str,
) -> Result<(String, Vec<u8>), String> {
    let key = allotment_key.trim();
    let (orig, stored): (String, String) = conn
        .query_row(
            "SELECT original_filename, stored_filename
             FROM allotment_pdfs WHERE allotment_key = ?1",
            params![key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| format!("No PDF is attached to allotment '{}'.", key))?;
    let path = allotment_pdfs_dir(db_path).join(&stored);
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("Stored PDF file '{}' not found on disk: {}", stored, e))?;
    let dl_name = if orig.trim().is_empty() {
        stored
    } else {
        orig
    };
    Ok((dl_name, bytes))
}

pub fn delete_allotment_pdf(
    conn: &mut Connection,
    db_path: &Path,
    allotment_key: &str,
) -> Result<AllotmentRecord, String> {
    let key = allotment_key.trim();
    let stored: Option<String> = conn
        .query_row(
            "SELECT stored_filename FROM allotment_pdfs WHERE allotment_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let before_allot = get_allotment_by_key(conn, key).ok();
    conn.execute(
        "DELETE FROM allotment_pdfs WHERE allotment_key = ?1",
        params![key],
    )
    .map_err(|e| format!("Failed deleting allotment PDF record: {}", e))?;
    if let Some(name) = stored {
        let path = allotment_pdfs_dir(db_path).join(name);
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    }
    let after_allot = get_allotment_by_key(conn, key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &after_allot.allotment_key,
        &after_allot.wbifms_allotment_id,
        "PDF_DELETED",
        "Removed attached PDF order",
        before_allot.as_ref().and_then(|a| serde_json::to_string(a).ok()),
        serde_json::to_string(&after_allot).ok(),
    );
    Ok(after_allot)
}

pub fn list_allotment_pdfs(conn: &Connection) -> Result<Vec<AllotmentPdfMeta>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT allotment_key, original_filename, stored_filename, size_bytes, uploaded_at
             FROM allotment_pdfs
             ORDER BY allotment_key ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(AllotmentPdfMeta {
                allotment_key: r.get(0)?,
                original_filename: r.get(1)?,
                stored_filename: r.get(2)?,
                size_bytes: r.get(3)?,
                uploaded_at: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn update_allotment(
    conn: &mut Connection,
    req: &UpdateAllotmentRequest,
) -> Result<AllotmentRecord, String> {
    let old_key = req.original_allotment_key.trim();
    if old_key.is_empty() {
        return Err("Original allotment key is required.".to_string());
    }
    let id = req.wbifms_allotment_id.trim();
    if id.is_empty() {
        return Err("Allotment / Sanction ID is required.".to_string());
    }
    let accounting = sanitize_hoa(&req.hoa_accounting);
    if accounting.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    let fy = req.financial_year.trim();
    if fy.is_empty() {
        return Err("Financial year is required.".to_string());
    }
    if !req.allotted_amount.is_finite()
        || req.allotted_amount < 0.0
        || !req.withdrawal.is_finite()
        || req.withdrawal < 0.0
    {
        return Err("Allotted and withdrawal amounts must be finite and non-negative.".to_string());
    }

    let existing = get_allotment_by_key(conn, old_key)
        .map_err(|_| format!("Allotment '{}' not found.", old_key))?;

    let new_key = if existing.hoa_accounting == accounting
        && existing.wbifms_allotment_id == id
    {
        old_key.to_string()
    } else {
        format!("{}|{}", accounting, id)
    };

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;

    if new_key != old_key {
        let collision: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM allotments WHERE allotment_key = ?1",
                params![new_key],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if collision > 0 {
            return Err(format!(
                "Another allotment already exists with key '{}'.",
                new_key
            ));
        }
    }

    tx.execute(
        "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, ?2)
         ON CONFLICT(hoa_accounting) DO UPDATE SET
            description = CASE WHEN ?2 != '' THEN ?2 ELSE hoa_master.description END",
        params![
            accounting,
            req.hoa_description.as_deref().unwrap_or("").trim()
        ],
    )
    .map_err(|e| format!("Failed updating HOA master '{}': {}", accounting, e))?;

    let allot_type = normalize_allotment_type(&req.allotment_type)?;

    tx.execute(
        "UPDATE allotments
         SET allotment_key = ?1,
             wbifms_allotment_id = ?2,
             hoa_accounting = ?3,
             financial_year = ?4,
             allotment_date = ?5,
             memo_no = ?6,
             agency_name = ?7,
             remarks = ?8,
             allotment_type = ?9,
             allotted_amount = ?10,
             withdrawal = ?11
         WHERE allotment_key = ?12",
        params![
            new_key,
            id,
            accounting,
            fy,
            req.allotment_date.trim(),
            req.memo_no.trim(),
            req.agency_name.trim(),
            req.remarks.trim(),
            allot_type,
            round_money(req.allotted_amount),
            round_money(req.withdrawal),
            old_key
        ],
    )
    .map_err(|e| format!("Failed updating allotment '{}': {}", old_key, e))?;

    if new_key != old_key {
        tx.execute(
            "UPDATE bill_allotment_map SET allotment_key = ?1 WHERE allotment_key = ?2",
            params![new_key, old_key],
        )
        .map_err(|e| format!("Failed updating linked bill charges: {}", e))?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    let updated = get_allotment_by_key(conn, &new_key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &updated.allotment_key,
        &updated.wbifms_allotment_id,
        "UPDATED",
        &format!(
            "Updated allotment (₹{:.2} -> ₹{:.2}, withdrawal ₹{:.2} -> ₹{:.2})",
            existing.allotted_amount, updated.allotted_amount, existing.withdrawal, updated.withdrawal
        ),
        serde_json::to_string(&existing).ok(),
        serde_json::to_string(&updated).ok(),
    );
    Ok(updated)
}

pub fn list_allotments(
    conn: &Connection,
    financial_year: Option<&str>,
    hoa_accounting: Option<&str>,
) -> Result<Vec<AllotmentRecord>, String> {
    let mut sql = String::from(
        "SELECT v.allotment_key, v.wbifms_allotment_id, v.hoa_accounting, v.hoa_description,
                v.financial_year, v.allotment_date, v.memo_no, v.agency_name, v.remarks,
                v.allotment_type, v.allotted_amount, v.withdrawal, v.net_allotted, v.total_billed,
                v.remaining_balance, v.imported_at,
                COALESCE(p.original_filename, ''), COALESCE(p.size_bytes, 0),
                COALESCE(p.uploaded_at, '')
         FROM v_allotment_balances v
         LEFT JOIN allotment_pdfs p ON p.allotment_key = v.allotment_key
         WHERE 1=1",
    );
    let mut bind_vals: Vec<String> = Vec::new();
    if let Some(fy) = financial_year {
        if !fy.trim().is_empty() && fy != "ALL" {
            bind_vals.push(fy.trim().to_string());
            sql.push_str(&format!(" AND v.financial_year = ?{}", bind_vals.len()));
        }
    }
    if let Some(hoa) = hoa_accounting {
        if !hoa.trim().is_empty() {
            bind_vals.push(sanitize_hoa(hoa));
            sql.push_str(&format!(" AND v.hoa_accounting = ?{}", bind_vals.len()));
        }
    }
    sql.push_str(" ORDER BY v.imported_at DESC, v.allotment_date DESC, v.wbifms_allotment_id ASC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let params_ref: Vec<&dyn rusqlite::ToSql> = bind_vals
        .iter()
        .map(|s| s as &dyn rusqlite::ToSql)
        .collect();

    let rows = stmt
        .query_map(params_ref.as_slice(), |row| {
            let pdf_filename: String = row.get(16)?;
            Ok(AllotmentRecord {
                allotment_key: row.get(0)?,
                wbifms_allotment_id: row.get(1)?,
                hoa_accounting: row.get(2)?,
                hoa_description: row.get(3)?,
                financial_year: row.get(4)?,
                allotment_date: row.get(5)?,
                memo_no: row.get(6)?,
                agency_name: row.get(7)?,
                remarks: row.get(8)?,
                allotment_type: row.get(9)?,
                allotted_amount: row.get(10)?,
                withdrawal: row.get(11)?,
                net_allotted: row.get(12)?,
                total_billed: row.get(13)?,
                remaining_balance: row.get(14)?,
                imported_at: row.get(15)?,
                has_pdf: !pdf_filename.is_empty(),
                pdf_filename,
                pdf_size_bytes: row.get(17)?,
                pdf_uploaded_at: row.get(18)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(rows)
}

pub fn get_dashboard_stats(
    conn: &Connection,
    financial_year: &str,
) -> Result<DashboardStats, String> {
    let filter_all = financial_year.trim().is_empty() || financial_year == "ALL";

    let hoa_balances: Vec<HoaClosingBalance> = if filter_all {
        let mut stmt = conn
            .prepare(
                "SELECT hoa_accounting, hoa_description, financial_year, allotment_count,
                        total_allotted, total_withdrawal, total_net_allotted,
                        total_expenditure, closing_balance
                 FROM v_hoa_closing_balance
                 ORDER BY financial_year DESC, hoa_accounting ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], map_hoa_closing_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT hoa_accounting, hoa_description, financial_year, allotment_count,
                        total_allotted, total_withdrawal, total_net_allotted,
                        total_expenditure, closing_balance
                 FROM v_hoa_closing_balance
                 WHERE financial_year = ?1
                 ORDER BY hoa_accounting ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![financial_year], map_hoa_closing_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let total_net_allotted: f64 = hoa_balances.iter().map(|h| h.total_net_allotted).sum();
    let total_expenditure: f64 = hoa_balances.iter().map(|h| h.total_expenditure).sum();
    let total_closing_balance: f64 = hoa_balances.iter().map(|h| h.closing_balance).sum();
    let total_allotments: i64 = hoa_balances.iter().map(|h| h.allotment_count).sum();

    let total_bills: i64 = if filter_all {
        conn.query_row("SELECT COUNT(*) FROM bills WHERE COALESCE(is_rejected, 0) = 0", [], |r| r.get(0))
            .unwrap_or(0)
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM bills WHERE COALESCE(is_rejected, 0) = 0 AND financial_year = ?1",
            params![financial_year],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };

    Ok(DashboardStats {
        financial_year: financial_year.to_string(),
        total_net_allotted: (total_net_allotted * 100.0).round() / 100.0,
        total_expenditure: (total_expenditure * 100.0).round() / 100.0,
        total_closing_balance: (total_closing_balance * 100.0).round() / 100.0,
        total_bills,
        total_allotments,
        hoa_balances,
    })
}

pub(super) fn map_hoa_closing_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HoaClosingBalance> {
    Ok(HoaClosingBalance {
        hoa_accounting: row.get(0)?,
        hoa_description: row.get(1)?,
        financial_year: row.get(2)?,
        allotment_count: row.get(3)?,
        total_allotted: row.get(4)?,
        total_withdrawal: row.get(5)?,
        total_net_allotted: row.get(6)?,
        total_expenditure: row.get(7)?,
        closing_balance: row.get(8)?,
    })
}

