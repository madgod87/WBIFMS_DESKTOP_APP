use super::*;

pub(super) fn current_indian_fy() -> String {
    use chrono::Datelike;
    let now = chrono::Local::now();
    let year = now.year();
    if now.month() >= 4 {
        format!("{}-{}", year, year + 1)
    } else {
        format!("{}-{}", year - 1, year)
    }
}

pub fn default_output_base_dir() -> String {
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(docs) = user_dirs.document_dir() {
            return docs.join("WBIFMS_Bills").display().to_string();
        }
        return user_dirs
            .home_dir()
            .join("WBIFMS_Bills")
            .display()
            .to_string();
    }
    "WBIFMS_Bills".to_string()
}

pub(super) fn seed_default_settings(conn: &Connection) -> Result<(), String> {
    let default_fy = current_indian_fy();
    let default_dir = default_output_base_dir();
    let defaults = [
        ("output_base_dir", default_dir.as_str()),
        ("office_name", ""),
        ("office_address", ""),
        ("office_email", ""),
        ("ddo_designation", ""),
        ("signature_office_name", ""),
        ("ddo_code", ""),
        ("treasury_name", ""),
        ("treasury_address", ""),
        ("emblem_path", ""),
        ("auto_backup_dir", ""),
        ("download_dir", ""),
        ("typst_binary_path", ""),
        ("default_fy", default_fy.as_str()),
    ];
    for (k, v) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value) VALUES (?1, ?2)",
            params![k, v],
        )
        .map_err(|e| format!("Failed seeding default setting {}: {}", k, e))?;
    }
    Ok(())
}

pub fn get_settings(conn: &Connection) -> Result<AppSettings, String> {
    let fetch = |key: &str, fallback: &str| -> String {
        conn.query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_else(|_| fallback.to_string())
    };
    let default_dir = default_output_base_dir();
    Ok(AppSettings {
        output_base_dir: fetch("output_base_dir", &default_dir),
        office_name: fetch("office_name", ""),
        office_address: fetch("office_address", ""),
        office_email: fetch("office_email", ""),
        ddo_designation: fetch("ddo_designation", ""),
        signature_office_name: fetch("signature_office_name", ""),
        ddo_code: fetch("ddo_code", ""),
        treasury_name: fetch("treasury_name", ""),
        treasury_address: fetch("treasury_address", ""),
        emblem_path: fetch("emblem_path", ""),
        auto_backup_dir: fetch("auto_backup_dir", ""),
        download_dir: fetch("download_dir", ""),
        backup_keep_count: fetch("backup_keep_count", "14").parse::<usize>().unwrap_or(14).clamp(1, 365),
        office_unit_name: fetch("office_unit_name", ""),
        gp_names_csv: fetch("gp_names_csv", ""),
        typst_binary_path: fetch("typst_binary_path", ""),
        default_fy: fetch("default_fy", &current_indian_fy()),
    })
}

pub fn save_settings(conn: &mut Connection, settings: &AppSettings) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let keep_str = settings.backup_keep_count.clamp(1, 365).to_string();
    let pairs = [
        ("output_base_dir", settings.output_base_dir.trim()),
        ("office_name", settings.office_name.trim()),
        ("office_address", settings.office_address.trim()),
        ("office_email", settings.office_email.trim()),
        ("ddo_designation", settings.ddo_designation.trim()),
        (
            "signature_office_name",
            settings.signature_office_name.trim(),
        ),
        ("ddo_code", settings.ddo_code.trim()),
        ("treasury_name", settings.treasury_name.trim()),
        ("treasury_address", settings.treasury_address.trim()),
        ("emblem_path", settings.emblem_path.trim()),
        ("auto_backup_dir", settings.auto_backup_dir.trim()),
        ("download_dir", settings.download_dir.trim()),
        ("backup_keep_count", keep_str.as_str()),
        ("office_unit_name", settings.office_unit_name.trim()),
        ("gp_names_csv", settings.gp_names_csv.trim()),
        ("typst_binary_path", settings.typst_binary_path.trim()),
        ("default_fy", settings.default_fy.trim()),
    ];
    for (k, v) in pairs {
        tx.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )
        .map_err(|e| format!("Failed updating setting {}: {}", k, e))?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_bill_types(
    conn: &Connection,
    include_inactive: bool,
) -> Result<Vec<BillTypeConfig>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT code, display_name, entry_mode, active, template_source
             FROM bill_types
             WHERE (?1 = 1 OR active = 1)
             ORDER BY created_at, code",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![include_inactive], |row| {
            Ok(BillTypeConfig {
                code: row.get(0)?,
                display_name: row.get(1)?,
                entry_mode: row.get(2)?,
                active: row.get::<_, i64>(3)? != 0,
                template_source: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string());
    rows
}

pub fn save_bill_type(conn: &mut Connection, bill_type: &BillTypeConfig) -> Result<(), String> {
    let code = bill_type.code.trim().to_ascii_uppercase();
    if code.is_empty()
        || code.len() > 32
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(
            "Bill type code must use 1–32 uppercase letters, digits, or underscores.".into(),
        );
    }
    let display_name = bill_type.display_name.trim();
    if display_name.is_empty() || display_name.len() > 100 {
        return Err("Bill type name is required and must be at most 100 characters.".into());
    }
    if !matches!(
        bill_type.entry_mode.as_str(),
        "STANDARD" | "BENEFICIARY" | "EMD"
    ) {
        return Err("Entry mode must be STANDARD, BENEFICIARY, or EMD.".into());
    }
    if bill_type.template_source.len() > 2 * 1024 * 1024 {
        return Err("Typst template must be no larger than 2 MB.".into());
    }
    let existing_active: Option<i64> = conn
        .query_row(
            "SELECT active FROM bill_types WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    if existing_active == Some(0) && bill_type.active {
        return Err(
            "Deactivated bill types stay archived. Create a new bill type with a new code instead."
                .into(),
        );
    }
    if existing_active == Some(1) && !bill_type.active {
        return Err("Use Deactivate & Reassign to archive this bill type safely.".into());
    }

    conn.execute(
        "INSERT INTO bill_types (code, display_name, entry_mode, active, template_source, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, datetime('now', 'localtime'))
         ON CONFLICT(code) DO UPDATE SET
           display_name = excluded.display_name,
           entry_mode = excluded.entry_mode,
           active = excluded.active,
           template_source = excluded.template_source,
           updated_at = excluded.updated_at",
        params![
            code,
            display_name,
            bill_type.entry_mode,
            bill_type.active,
            bill_type.template_source
        ],
    )
    .map_err(|e| format!("Failed saving bill type: {}", e))?;
    Ok(())
}

pub fn deactivate_bill_type(
    conn: &mut Connection,
    code: &str,
    request: &DeactivateBillTypeRequest,
) -> Result<usize, String> {
    let code = code.trim().to_ascii_uppercase();
    let replacement = request.replacement_code.trim().to_ascii_uppercase();
    if code == replacement {
        return Err("Choose a different active bill type for reassignment.".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let replacement_active: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![replacement],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if replacement_active == 0 {
        return Err("Replacement bill type must exist and be active.".into());
    }
    let source_active: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![code],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if source_active == 0 {
        return Err(format!("Bill type '{}' is not active.", code));
    }
    let bill_ids = {
        let mut stmt = tx
            .prepare("SELECT bill_id FROM bills WHERE bill_type = ?1 ORDER BY bill_id")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![code], |row| row.get::<_, i64>(0))
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        rows
    };
    let before_details = bill_ids
        .iter()
        .map(|bill_id| get_bill_detail(&tx, *bill_id))
        .collect::<Result<Vec<_>, _>>()?;
    let moved = tx
        .execute(
            "UPDATE bills SET bill_type = ?1 WHERE bill_type = ?2",
            params![replacement, code],
        )
        .map_err(|e| format!("Failed reassigning existing bills: {}", e))?;
    for before in &before_details {
        let after = get_bill_detail(&tx, before.bill_id)?;
        insert_bill_audit_history(
            &tx,
            "bill_type_deactivation_reassigned",
            current_audit_actor(),
            Some(before),
            Some(&after),
        )?;
    }
    tx.execute(
        "UPDATE bill_types SET active = 0, updated_at = datetime('now', 'localtime') WHERE code = ?1",
        params![code],
    )
    .map_err(|e| format!("Failed deactivating bill type: {}", e))?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_type_deactivated', ?1, ?2)",
        params![
            code,
            format!("Reassigned {} bill(s) to {}", moved, replacement)
        ],
    )
    .map_err(|e| format!("Failed recording bill type reassignment: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(moved)
}

pub fn reassign_selected_bill_types(
    conn: &mut Connection,
    bill_ids: &[i64],
    expected_source_code: &str,
    target_code: &str,
) -> Result<usize, String> {
    let source = expected_source_code.trim().to_ascii_uppercase();
    let target = target_code.trim().to_ascii_uppercase();
    if bill_ids.is_empty() {
        return Err("Select at least one bill to reassign.".into());
    }
    if bill_ids.len() > 5000 {
        return Err("A single bill-type change is limited to 5,000 bills.".into());
    }
    if source.is_empty() || target.is_empty() || source == target {
        return Err("Choose different source and target bill types.".into());
    }
    let unique_ids: std::collections::HashSet<i64> = bill_ids.iter().copied().collect();
    if unique_ids.len() != bill_ids.len() || unique_ids.iter().any(|bill_id| *bill_id <= 0) {
        return Err("The selected bill IDs are invalid or duplicated.".into());
    }

    let tx = conn.transaction().map_err(|error| error.to_string())?;
    let target_active: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![target],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if target_active == 0 {
        return Err(format!("Target bill type '{}' is not active.", target));
    }

    let mut before_details = Vec::with_capacity(bill_ids.len());
    for bill_id in bill_ids {
        let detail = get_bill_detail(&tx, *bill_id)?;
        if detail.bill_type != source {
            return Err(format!(
                "Bill '{}' is currently type '{}', not '{}'; no bills were changed.",
                detail.bill_no, detail.bill_type, source
            ));
        }
        before_details.push(detail);
    }

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let target_uses_status = supports_bill_and_file_status(&target);
    for before in &before_details {
        let (next_bs, next_fs, next_bs_ts, next_fs_ts) = if target_uses_status {
            let bs = if before.bill_status.trim().is_empty() {
                "Prepared".to_string()
            } else {
                before.bill_status.clone()
            };
            let fs = if before.file_prep_status.trim().is_empty() {
                "Pending".to_string()
            } else {
                before.file_prep_status.clone()
            };
            let b_ts = if before.bill_status_updated_at.trim().is_empty() {
                now_ts.clone()
            } else {
                before.bill_status_updated_at.clone()
            };
            let f_ts = if before.file_prep_status_updated_at.trim().is_empty() {
                now_ts.clone()
            } else {
                before.file_prep_status_updated_at.clone()
            };
            (bs, fs, b_ts, f_ts)
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
        tx.execute(
            "UPDATE bills SET
                bill_type = ?1,
                bill_status = ?2,
                file_prep_status = ?3,
                bill_status_updated_at = ?4,
                file_prep_status_updated_at = ?5
             WHERE bill_id = ?6",
            params![target, next_bs, next_fs, next_bs_ts, next_fs_ts, before.bill_id],
        )
        .map_err(|error| {
            format!(
                "Failed changing bill type for '{}': {}",
                before.bill_no, error
            )
        })?;
        let after = get_bill_detail(&tx, before.bill_id)?;
        insert_bill_audit_history(
            &tx,
            "bill_type_reassigned",
            current_audit_actor(),
            Some(before),
            Some(&after),
        )?;
    }
    tx.commit().map_err(|error| error.to_string())?;
    Ok(before_details.len())
}

pub fn delete_inactive_bill_type(conn: &mut Connection, code: &str) -> Result<(), String> {
    let code = code.trim().to_ascii_uppercase();
    if code.is_empty() {
        return Err("Bill type code is required.".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let active: Option<i64> = tx
        .query_row(
            "SELECT active FROM bill_types WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(active_flag) = active else {
        return Err(format!("Bill type '{}' was not found.", code));
    };
    if active_flag != 0 {
        return Err(format!(
            "Bill type '{}' is still active. Deactivate & Reassign it before deleting.",
            code
        ));
    }
    let ref_bills: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE bill_type = ?1",
            params![code],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if ref_bills > 0 {
        return Err(format!(
            "Cannot delete '{}': {} existing bill(s) still reference this type.",
            code, ref_bills
        ));
    }
    tx.execute("DELETE FROM bill_types WHERE code = ?1", params![code])
        .map_err(|e| format!("Failed deleting bill type '{}': {}", code, e))?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_type_deleted', ?1, 'Deleted inactive bill type permanently')",
        params![code],
    )
    .map_err(|e| format!("Failed logging bill type deletion: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn today_iso_date() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn get_last_backup_date(conn: &Connection) -> String {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = 'last_backup_date'",
        [],
        |r| r.get::<_, String>(0),
    )
    .unwrap_or_default()
}

pub fn record_backup_today(conn: &Connection) -> Result<String, String> {
    let today = today_iso_date();
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES ('last_backup_date', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![today],
    )
    .map_err(|e| format!("Failed recording backup date: {}", e))?;
    Ok(today)
}

/// Creates a self-contained, single-file cross-platform SQLite snapshot via `VACUUM INTO`.
pub fn export_portable_backup_bytes(conn: &Connection) -> Result<Vec<u8>, String> {
    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let temp_db = std::env::temp_dir().join(format!("wbifms_portable_bak_{}.db", stamp));
    if temp_db.exists() {
        let _ = std::fs::remove_file(&temp_db);
    }
    conn.execute("VACUUM INTO ?1", params![temp_db.display().to_string()])
        .map_err(|e| format!("SQLite VACUUM INTO backup failed: {}", e))?;
    let bytes =
        std::fs::read(&temp_db).map_err(|e| format!("Failed reading portable backup file: {}", e));
    let _ = std::fs::remove_file(&temp_db);
    let data = bytes?;
    let _ = record_backup_today(conn);
    Ok(data)
}

/// Writes today's portable backup to `auto_backup_dir` if configured (skips if already created today unless `force` is true).
pub fn run_daily_auto_backup(conn: &Connection, force: bool) -> Result<Option<String>, String> {
    let settings = get_settings(conn)?;
    let dir_str = settings.auto_backup_dir.trim();
    if dir_str.is_empty() {
        return Ok(None);
    }
    let dir = Path::new(dir_str);
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "Failed creating auto-backup folder '{}': {}",
            dir.display(),
            e
        )
    })?;

    let today = today_iso_date();
    let dest = dir.join(format!("wbifms_backup_{}.db", today));
    if dest.exists() && !force {
        let _ = record_backup_today(conn);
        return Ok(None);
    }

    let tmp = dir.join(format!("wbifms_backup_{}.db.tmp", today));
    if tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
    }
    conn.execute("VACUUM INTO ?1", params![tmp.display().to_string()])
        .map_err(|e| format!("Daily auto-backup failed: {}", e))?;
    // Verify integrity of the backup before rotating it into place
    if let Ok(check_conn) = Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
        let integrity: String = check_conn
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .unwrap_or_else(|_| "error".to_string());
        if !integrity.eq_ignore_ascii_case("ok") {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Auto-backup integrity check failed: {}", integrity));
        }
    }
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp, &dest)
        .map_err(|e| format!("Failed finalizing auto-backup '{}': {}", dest.display(), e))?;
    let _ = record_backup_today(conn);

    // Retention pruning: keep only the newest `backup_keep_count` daily backup files
    let keep = settings.backup_keep_count.clamp(1, 365);
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut backups: Vec<(String, std::path::PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("wbifms_backup_") && name.ends_with(".db") {
                    Some((name, e.path()))
                } else {
                    None
                }
            })
            .collect();
        backups.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, old_path) in backups.into_iter().skip(keep) {
            let _ = std::fs::remove_file(old_path);
        }
    }

    Ok(Some(dest.display().to_string()))
}

pub fn validate_backup_sqlite(path: &Path) -> Result<(i64, i64, i64), String> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Not a valid SQLite database: {}", e))?;

    let check_table = |name: &str| -> Result<i64, String> {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![name],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists == 0 {
            return Err(format!(
                "Uploaded .db is missing required table '{}'.",
                name
            ));
        }
        conn.query_row(&format!("SELECT COUNT(*) FROM {}", name), [], |r| r.get(0))
            .map_err(|e| e.to_string())
    };

    let hoas = check_table("hoa_master")?;
    let allotments = check_table("allotments")?;
    let bills = check_table("bills")?;
    Ok((hoas, allotments, bills))
}

pub fn delete_all_data_with_backup(
    conn: &mut Connection,
    db_path: &Path,
) -> Result<DeleteAllDataResult, String> {
    let bytes = export_portable_backup_bytes(conn)?;
    let settings = get_settings(conn)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S");
    let filename = format!("wbifms_pre_delete_{}.db", stamp);

    let backup_dir = if !settings.auto_backup_dir.trim().is_empty() {
        Path::new(settings.auto_backup_dir.trim()).to_path_buf()
    } else if let Some(parent) = db_path.parent() {
        parent.to_path_buf()
    } else {
        std::env::temp_dir()
    };
    std::fs::create_dir_all(&backup_dir).map_err(|e| {
        format!(
            "Failed creating backup folder '{}': {}",
            backup_dir.display(),
            e
        )
    })?;
    let backup_path = backup_dir.join(&filename);
    std::fs::write(&backup_path, &bytes).map_err(|e| {
        format!(
            "Failed saving backup file '{}' before deleting data: {}",
            backup_path.display(),
            e
        )
    })?;

    // If auto_backup_dir was used, also save a safety copy beside wbifms.db when possible
    if !settings.auto_backup_dir.trim().is_empty() {
        if let Some(parent) = db_path.parent() {
            if parent != backup_dir {
                let _ = std::fs::write(parent.join(&filename), &bytes);
            }
        }
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch(
        "
        DELETE FROM undo_stack;
        DELETE FROM bill_audit_history;
        DELETE FROM audit_events;
        DELETE FROM bill_allotment_map;
        DELETE FROM bill_ftos;
        DELETE FROM beneficiaries;
        DELETE FROM bills;
        DELETE FROM allotments;
        DELETE FROM hoa_master;
        DELETE FROM financial_years;
        ",
    )
    .map_err(|e| format!("Failed clearing database records: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;

    let backup_str = backup_path.display().to_string();
    Ok(DeleteAllDataResult {
        backup_path: backup_str.clone(),
        message: format!(
            "All allotments, bills, beneficiaries, HOAs, and custom financial years were deleted. Backup saved at: {}",
            backup_str
        ),
    })
}

pub(super) fn canonicalize_financial_year(raw_fy: &str) -> Result<String, String> {
    let trimmed = raw_fy.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 2 || parts[0].len() != 4 || parts[1].len() != 4 {
        return Err("Financial year must be in YYYY-YYYY format (for example, 2027-2028).".into());
    }
    let y1: i32 = parts[0]
        .parse()
        .map_err(|_| "Financial year must start with a 4-digit year.".to_string())?;
    let y2: i32 = parts[1]
        .parse()
        .map_err(|_| "Financial year must end with a 4-digit year.".to_string())?;
    if y2 != y1 + 1 {
        return Err(format!(
            "Invalid financial year '{}': second year must be {}.",
            trimmed,
            y1 + 1
        ));
    }
    Ok(format!("{}-{}", y1, y2))
}

pub fn create_financial_year(conn: &Connection, raw_fy: &str) -> Result<String, String> {
    let canonical = canonicalize_financial_year(raw_fy)?;
    conn.execute(
        "INSERT OR IGNORE INTO financial_years (financial_year) VALUES (?1)",
        params![canonical],
    )
    .map_err(|e| format!("Failed creating financial year '{}': {}", canonical, e))?;
    Ok(canonical)
}

/// Renames a financial year across `financial_years`, `bills`, `allotments`,
/// `bill_audit_history`, and `app_settings.default_fy`.
pub fn update_financial_year(
    conn: &mut Connection,
    old_fy: &str,
    new_fy: &str,
) -> Result<String, String> {
    let old_trimmed = old_fy.trim();
    if old_trimmed.is_empty() || old_trimmed.eq_ignore_ascii_case("ALL") {
        return Err("Select a valid financial year to edit.".into());
    }
    let new_canonical = canonicalize_financial_year(new_fy)?;
    if old_trimmed == new_canonical {
        conn.execute(
            "INSERT OR IGNORE INTO financial_years (financial_year) VALUES (?1)",
            params![new_canonical],
        )
        .map_err(|e| e.to_string())?;
        return Ok(new_canonical);
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let collision_bill: Option<String> = tx
        .query_row(
            "SELECT b1.bill_no
             FROM bills b1
             JOIN bills b2 ON b1.bill_no = b2.bill_no
             WHERE b1.financial_year = ?1 AND b2.financial_year = ?2
             LIMIT 1",
            params![old_trimmed, new_canonical],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(bill_no) = collision_bill {
        return Err(format!(
            "Cannot rename FY '{}' to '{}': bill number '{}' already exists in {}.",
            old_trimmed, new_canonical, bill_no, new_canonical
        ));
    }

    tx.execute(
        "INSERT OR IGNORE INTO financial_years (financial_year) VALUES (?1)",
        params![new_canonical],
    )
    .map_err(|e| format!("Failed creating target financial year '{}': {}", new_canonical, e))?;

    tx.execute(
        "DELETE FROM financial_years WHERE financial_year = ?1",
        params![old_trimmed],
    )
    .map_err(|e| format!("Failed removing old financial year '{}': {}", old_trimmed, e))?;

    let moved_bills = tx
        .execute(
            "UPDATE bills SET financial_year = ?1 WHERE financial_year = ?2",
            params![new_canonical, old_trimmed],
        )
        .map_err(|e| format!("Failed updating bills financial year: {}", e))?;

    let moved_allotments = tx
        .execute(
            "UPDATE allotments SET financial_year = ?1 WHERE financial_year = ?2",
            params![new_canonical, old_trimmed],
        )
        .map_err(|e| format!("Failed updating allotments financial year: {}", e))?;

    tx.execute(
        "UPDATE bill_audit_history SET financial_year = ?1 WHERE financial_year = ?2",
        params![new_canonical, old_trimmed],
    )
    .map_err(|e| format!("Failed updating bill audit history financial year: {}", e))?;

    tx.execute(
        "UPDATE app_settings SET value = ?1 WHERE key = 'default_fy' AND value = ?2",
        params![new_canonical, old_trimmed],
    )
    .map_err(|e| format!("Failed updating default financial year setting: {}", e))?;

    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('financial_year_updated', ?1, ?2)",
        params![
            new_canonical,
            format!(
                "Renamed FY '{}' to '{}' ({} bill(s), {} allotment(s))",
                old_trimmed, new_canonical, moved_bills, moved_allotments
            )
        ],
    )
    .map_err(|e| format!("Failed logging financial year edit: {}", e))?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(new_canonical)
}

/// Deletes a financial year only if it contains no bills (and no allotments or current system FY).
pub fn delete_financial_year(conn: &mut Connection, raw_fy: &str) -> Result<(), String> {
    let target = raw_fy.trim();
    if target.is_empty() || target.eq_ignore_ascii_case("ALL") {
        return Err("Select a valid financial year to delete.".into());
    }
    if target == current_indian_fy() {
        return Err(format!(
            "Cannot delete the active system Financial Year '{}'.",
            target
        ));
    }

    let bill_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE financial_year = ?1",
            params![target],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if bill_count > 0 {
        return Err(format!(
            "Cannot delete Financial Year '{}': {} bill(s) exist in it. Financial years with bill data can only be edited.",
            target, bill_count
        ));
    }

    let allotment_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM allotments WHERE financial_year = ?1",
            params![target],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if allotment_count > 0 {
        return Err(format!(
            "Cannot delete Financial Year '{}': {} allotment record(s) still reference it. Edit it instead or clear those allotments first.",
            target, allotment_count
        ));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let affected = tx
        .execute(
            "DELETE FROM financial_years WHERE financial_year = ?1",
            params![target],
        )
        .map_err(|e| format!("Failed deleting financial year '{}': {}", target, e))?;
    if affected == 0 {
        return Err(format!("Financial Year '{}' was not found.", target));
    }

    let fallback_fy = current_indian_fy();
    tx.execute(
        "UPDATE app_settings SET value = ?1 WHERE key = 'default_fy' AND value = ?2",
        params![fallback_fy, target],
    )
    .map_err(|e| format!("Failed resetting default_fy setting: {}", e))?;

    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('financial_year_deleted', ?1, 'Deleted unused financial year (0 bills)')",
        params![target],
    )
    .map_err(|e| format!("Failed logging financial year deletion: {}", e))?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_financial_years(conn: &Connection) -> Result<Vec<String>, String> {
    let current_fy = current_indian_fy();
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT financial_year FROM (
                SELECT financial_year FROM financial_years
                UNION
                SELECT financial_year FROM allotments
                UNION
                SELECT financial_year FROM bills
                UNION
                SELECT ?1 AS financial_year
            ) WHERE TRIM(financial_year) != ''
            ORDER BY financial_year DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![current_fy], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn list_hoas(conn: &Connection) -> Result<Vec<HoaMaster>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT hoa_accounting, hoa_wbifms_raw, description
             FROM hoa_master
             ORDER BY hoa_accounting ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(HoaMaster {
                hoa_accounting: row.get(0)?,
                hoa_wbifms_raw: row.get(1)?,
                description: row.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn upsert_hoa(conn: &Connection, hoa: &HoaMaster) -> Result<HoaMaster, String> {
    let accounting = sanitize_hoa(&hoa.hoa_accounting);
    if accounting.is_empty() {
        return Err("Head of Account cannot be empty.".to_string());
    }
    let raw = if hoa.hoa_wbifms_raw.trim().is_empty() {
        accounting.clone()
    } else {
        hoa.hoa_wbifms_raw.trim().to_string()
    };
    conn.execute(
        "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(hoa_accounting) DO UPDATE SET
            hoa_wbifms_raw = excluded.hoa_wbifms_raw,
            description = excluded.description",
        params![accounting, raw, hoa.description.trim()],
    )
    .map_err(|e| format!("Failed saving HOA master record: {}", e))?;

    Ok(HoaMaster {
        hoa_accounting: accounting,
        hoa_wbifms_raw: raw,
        description: hoa.description.trim().to_string(),
    })
}

pub fn delete_hoa(conn: &Connection, hoa_accounting: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM hoa_master WHERE hoa_accounting = ?1",
        params![hoa_accounting],
    )
    .map_err(|e| {
        format!(
            "Cannot delete HOA '{}' (it may be referenced by existing allotments or bills): {}",
            hoa_accounting, e
        )
    })?;
    Ok(())
}

