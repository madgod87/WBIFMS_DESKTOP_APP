use super::*;

pub(super) async fn list_profiles_handler(
    State(state): State<Arc<AppState>>,
) -> ApiResult<crate::profiles::ProfilesRegistry> {
    Ok(Json(crate::profiles::load_registry(
        &state.base_data_dir,
        &state.default_db_path,
    )))
}

#[derive(Deserialize)]
pub(super) struct CreateProfileReq {
    name: String,
    #[serde(default)]
    ddo_code: String,
}

pub(super) async fn create_profile_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateProfileReq>,
) -> ApiResult<crate::profiles::OfficeProfile> {
    let created = crate::profiles::create_profile(
        &state.base_data_dir,
        &state.default_db_path,
        &req.name,
        &req.ddo_code,
    )
    .map_err(db_err)?;
    // Initialize the new empty SQLite DB right away so DDO Code & schema are seeded
    let p = PathBuf::from(&created.db_path);
    if let Ok(mut conn) = db::open_and_init_db(&p) {
        if !created.ddo_code.is_empty() {
            if let Ok(mut cfg) = db::get_settings(&conn) {
                cfg.ddo_code = created.ddo_code.clone();
                cfg.office_name = created.name.clone();
                let _ = db::save_settings(&mut conn, &cfg);
            }
        }
    }
    Ok(Json(created))
}

#[derive(Deserialize)]
pub(super) struct SwitchProfileReq {
    profile_id: String,
}

pub(super) fn swap_validated_sqlite_file(
    state: &Arc<AppState>,
    temp_upload: &std::path::Path,
    cur_db_path: &std::path::Path,
    bundle_pdfs: &[(String, Vec<u8>)],
) -> Result<usize, (StatusCode, String)> {
    if let Ok(mut rg) = state.read_db.lock() {
        *rg = None;
    }
    let mut db_guard = state.db.lock().map_err(|e| internal_err(e.to_string()))?;

    // Save a safety pre-restore snapshot alongside wbifms.db before modifying anything.
    let mut safety_path: Option<PathBuf> = None;
    if let Ok(pre_bytes) = db::export_portable_backup_bytes(&db_guard) {
        if let Some(parent) = cur_db_path.parent() {
            let safety_name = format!(
                "wbifms_pre_restore_{}.db",
                chrono::Local::now().format("%Y-%m-%d_%H%M%S")
            );
            let candidate = parent.join(safety_name);
            if std::fs::write(&candidate, pre_bytes).is_ok() {
                safety_path = Some(candidate);
            }
        }
    }

    // Release file handle on Windows before replacing wbifms.db.
    let mem_placeholder = rusqlite::Connection::open_in_memory()
        .map_err(|e| internal_err(format!("Failed preparing connection swap: {}", e)))?;
    let old_conn = std::mem::replace(&mut *db_guard, mem_placeholder);
    drop(old_conn);

    // Move existing DB aside temporarily so a failed copy never leaves an empty in-memory DB.
    let rollback_path = cur_db_path.with_extension("db.rollback");
    let had_original = cur_db_path.exists();
    if had_original {
        let _ = std::fs::remove_file(&rollback_path);
        if let Err(err) = std::fs::rename(cur_db_path, &rollback_path) {
            if let Ok(reopened) = db::open_and_init_db(cur_db_path) {
                *db_guard = reopened;
            }
            drop(db_guard);
            if let Ok(mut rg) = state.read_db.lock() {
                *rg = crate::open_read_only_conn(cur_db_path).ok();
            }
            return Err(internal_err(format!("Failed staging rollback copy: {}", err)));
        }
    }

    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{}", cur_db_path.display(), suffix));
        if sidecar.exists() {
            let _ = std::fs::remove_file(&sidecar);
        }
    }

    if let Err(err) = std::fs::copy(temp_upload, cur_db_path) {
        let _ = std::fs::remove_file(temp_upload);
        if had_original && rollback_path.exists() {
            let _ = std::fs::rename(&rollback_path, cur_db_path);
        }
        match db::open_and_init_db(cur_db_path) {
            Ok(reopened) => *db_guard = reopened,
            Err(reopen_err) => {
                crate::logging::log_error(&format!(
                    "CRITICAL: Failed reopening original DB after restore copy error: {}",
                    reopen_err
                ));
            }
        }
        drop(db_guard);
        if let Ok(mut rg) = state.read_db.lock() {
            *rg = crate::open_read_only_conn(cur_db_path).ok();
        }
        return Err(internal_err(format!("Failed replacing database file: {}", err)));
    }
    let _ = std::fs::remove_file(temp_upload);

    let new_conn = match db::open_and_init_db(cur_db_path) {
        Ok(c) => c,
        Err(err) => {
            // Roll back to the original database file on init failure.
            if had_original && rollback_path.exists() {
                let _ = std::fs::remove_file(cur_db_path);
                let _ = std::fs::rename(&rollback_path, cur_db_path);
                if let Ok(reopened) = db::open_and_init_db(cur_db_path) {
                    *db_guard = reopened;
                }
            } else if let Some(sp) = safety_path.as_deref() {
                let _ = std::fs::copy(sp, cur_db_path);
                if let Ok(reopened) = db::open_and_init_db(cur_db_path) {
                    *db_guard = reopened;
                }
            }
            drop(db_guard);
            if let Ok(mut rg) = state.read_db.lock() {
                *rg = crate::open_read_only_conn(cur_db_path).ok();
            }
            return Err(internal_err(format!(
                "Restored DB initialization failed (rolled back to previous database): {}",
                err
            )));
        }
    };
    let _ = std::fs::remove_file(&rollback_path);

    let mut pdfs_restored = 0usize;
    if !bundle_pdfs.is_empty() {
        let pdf_dir = db::allotment_pdfs_dir(cur_db_path);
        std::fs::create_dir_all(&pdf_dir)
            .map_err(|e| internal_err(format!("Failed creating allotment_pdfs dir: {}", e)))?;
        for (fname, content) in bundle_pdfs {
            if std::fs::write(pdf_dir.join(fname), content).is_ok() {
                pdfs_restored += 1;
            }
        }
    }

    *db_guard = new_conn;
    drop(db_guard);
    if let Ok(mut rg) = state.read_db.lock() {
        *rg = crate::open_read_only_conn(cur_db_path).ok();
    }
    Ok(pdfs_restored)
}

pub(super) async fn list_undo_handler(
    State(state): State<Arc<AppState>>,
) -> ApiResult<crate::undo::UndoListResponse> {
    run_read_db(state, move |conn| {
        crate::undo::list_recent_undo_items(conn)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn execute_undo_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<crate::undo::UndoExecuteResponse> {
    run_db(state, move |conn, _| {
        crate::undo::execute_undo(conn, id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn save_download_to_configured_dir_handler(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<serde_json::Value> {
    let mut raw_filename = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        match field.name() {
            Some("filename") => raw_filename = field.text().await.unwrap_or_default(),
            Some("file") => {
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| db_err(format!("Failed reading download bytes: {}", e)))?
                        .to_vec(),
                );
            }
            _ => {}
        }
    }
    let bytes = file_bytes.ok_or_else(|| db_err("Missing file payload.".into()))?;
    let download_dir = run_read_db(state, move |conn| {
        db::get_settings(conn)
            .map(|s| s.download_dir)
            .map_err(db_err)
    })
    .await?;
    let trimmed = download_dir.trim();
    if trimmed.is_empty() {
        return Err(db_err("No custom download folder configured.".into()));
    }
    let dir = PathBuf::from(trimmed);
    let saved_path = run_blocking(move || {
        std::fs::create_dir_all(&dir)
            .map_err(|e| internal_err(format!("Failed creating download folder: {}", e)))?;
        // Strip any directory traversal components, then sanitize filename for Windows/Linux.
        let base_only = raw_filename
            .replace('\\', "/")
            .rsplit('/')
            .next()
            .unwrap_or("download.bin")
            .trim()
            .to_string();
        let clean_name = sanitize_windows_name(&base_only);
        let safe_name = if clean_name.is_empty() {
            "wbifms_download.bin".to_string()
        } else {
            clean_name
        };

        let mut target = dir.join(&safe_name);
        if target.exists() {
            let stem = PathBuf::from(&safe_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("wbifms_download")
                .to_string();
            let ext = PathBuf::from(&safe_name)
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| format!(".{}", e))
                .unwrap_or_default();
            for n in 1..=999 {
                let candidate = dir.join(format!("{} ({}){}", stem, n, ext));
                if !candidate.exists() {
                    target = candidate;
                    break;
                }
            }
        }
        std::fs::write(&target, &bytes)
            .map_err(|e| internal_err(format!("Failed saving file to download folder: {}", e)))?;
        Ok(target)
    })
    .await?;
    Ok(Json(serde_json::json!({
        "saved_path": saved_path.display().to_string(),
        "filename": saved_path.file_name().and_then(|s| s.to_str()).unwrap_or(""),
    })))
}

pub(super) async fn open_download_dir_handler(
    State(state): State<Arc<AppState>>,
) -> ApiResult<serde_json::Value> {
    let download_dir = run_read_db(state, move |conn| {
        db::get_settings(conn)
            .map(|s| s.download_dir)
            .map_err(db_err)
    })
    .await?;
    let trimmed = download_dir.trim().to_string();
    let target = if !trimmed.is_empty() {
        PathBuf::from(trimmed)
    } else if let Some(ud) = directories::UserDirs::new() {
        ud.download_dir()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| ud.home_dir().to_path_buf())
    } else {
        return Err(db_err("Could not determine default Downloads folder.".into()));
    };
    let display = target.display().to_string();
    run_blocking(move || {
        std::fs::create_dir_all(&target)
            .map_err(|e| internal_err(format!("Failed creating folder: {}", e)))?;
        #[cfg(not(target_os = "android"))]
        open::that_detached(&target)
            .map_err(|e| internal_err(format!("Failed opening folder: {}", e)))?;
        Ok(())
    })
    .await?;
    Ok(Json(serde_json::json!({ "opened": display })))
}

pub(super) async fn switch_profile_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SwitchProfileReq>,
) -> ApiResult<crate::profiles::OfficeProfile> {
    let profile_id = req.profile_id;
    let state_bg = state.clone();
    let target = run_blocking(move || {
        // Validate profile and open DB BEFORE persisting active_id in profiles.json.
        let reg = crate::profiles::load_registry(&state_bg.base_data_dir, &state_bg.default_db_path);
        let candidate = reg
            .profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or_else(|| db_err(format!("Profile '{}' not found.", profile_id)))?;
        let new_path = PathBuf::from(&candidate.db_path);
        let new_conn = db::open_and_init_db(&new_path).map_err(db_err)?;
        let new_read = crate::open_read_only_conn(&new_path).ok();
        let target = crate::profiles::set_active_profile(
            &state_bg.base_data_dir,
            &state_bg.default_db_path,
            &profile_id,
        )
        .map_err(db_err)?;

        if let Ok(mut rg) = state_bg.read_db.lock() {
            *rg = None;
        }
        if let Ok(mut dg) = state_bg.db.lock() {
            *dg = new_conn;
        }
        if let Ok(mut pg) = state_bg.db_path.lock() {
            *pg = new_path;
        }
        if let Ok(mut rg) = state_bg.read_db.lock() {
            *rg = new_read;
        }
        Ok(target)
    })
    .await?;
    Ok(Json(target))
}

#[derive(Deserialize)]
pub(super) struct PasswordReq {
    password: String,
}

pub(super) async fn backup_encrypted_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PasswordReq>,
) -> Result<Response, (StatusCode, String)> {
    let raw = run_db(state, move |conn, _| {
        db::export_portable_backup_bytes(conn).map_err(db_err)
    })
    .await?;
    let password = req.password;
    let encrypted = run_blocking(move || {
        crate::encrypted_backup::encrypt_backup(&raw, &password).map_err(db_err)
    })
    .await?;
    let fname = format!(
        "wbifms_encrypted_backup_{}.wbenc",
        chrono::Local::now().format("%Y-%m-%d")
    );
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", fname),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        encrypted,
    )
        .into_response())
}

pub(super) async fn restore_encrypted_handler(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<DatabaseRestoreSummary> {
    let mut password = String::new();
    let mut blob: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        match field.name() {
            Some("password") => password = field.text().await.unwrap_or_default(),
            Some("file") => {
                blob = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| db_err(format!("Failed reading file: {}", e)))?
                        .to_vec(),
                );
            }
            _ => {}
        }
    }
    let enc_bytes = blob.ok_or_else(|| db_err("Please select an encrypted .wbenc backup file.".into()))?;
    let state_bg = state.clone();
    let summary = run_blocking(move || {
        let plain = crate::encrypted_backup::decrypt_backup(&enc_bytes, &password).map_err(db_err)?;
        let temp = std::env::temp_dir().join(format!(
            "wbifms_enc_restore_{}.db",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::write(&temp, &plain).map_err(|e| internal_err(e.to_string()))?;
        let (hoas, allots, bills) = match db::validate_backup_sqlite(&temp) {
            Ok(c) => c,
            Err(e) => {
                let _ = std::fs::remove_file(&temp);
                return Err(db_err(e));
            }
        };
        let db_path = state_bg.current_db_path();
        let pdfs_restored = swap_validated_sqlite_file(&state_bg, &temp, &db_path, &[])?;
        Ok(DatabaseRestoreSummary {
            hoas_count: hoas,
            allotments_count: allots,
            bills_count: bills,
            pdfs_restored,
            message: format!(
                "Encrypted backup restored ({} HOAs, {} Allotments, {} Bills). A safety pre-restore snapshot was saved alongside your DB.",
                hoas, allots, bills
            ),
        })
    })
    .await?;
    Ok(Json(summary))
}


pub(super) async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}


pub(super) async fn get_settings(State(state): State<Arc<AppState>>) -> ApiResult<AppSettings> {
    run_db(state, |conn, _| {
        db::get_settings(conn).map(Json).map_err(db_err)
    })
    .await
}

pub(super) async fn get_typst_status(State(state): State<Arc<AppState>>) -> ApiResult<TypstStatus> {
    let typst_path = run_db(state, |conn, _| {
        db::get_settings(conn)
            .map(|s| s.typst_binary_path)
            .map_err(db_err)
    })
    .await?;
    run_blocking(move || Ok(Json(detect_typst_status(&typst_path)))).await
}

pub(super) async fn save_settings(
    State(state): State<Arc<AppState>>,
    Json(settings): Json<AppSettings>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        db::save_settings(conn, &settings).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

pub(super) async fn list_bill_types(State(state): State<Arc<AppState>>) -> ApiResult<Vec<BillTypeConfig>> {
    run_db(state, |conn, _| {
        db::list_bill_types(conn, true).map(Json).map_err(db_err)
    })
    .await
}

pub(super) async fn save_bill_type(
    State(state): State<Arc<AppState>>,
    Json(bill_type): Json<BillTypeConfig>,
) -> ApiResult<BillTypeSaveResponse> {
    let settings = run_db(state.clone(), |conn, _| {
        db::get_settings(conn).map_err(db_err)
    })
    .await?;
    let db_path = state.current_db_path();
    let bt_for_validate = bill_type.clone();
    let validation_message = run_blocking(move || {
        if bt_for_validate.template_source.trim().is_empty() {
            Ok("Using the built-in template; no custom source to validate.".to_string())
        } else {
            match validate_bill_type_template(
                &bt_for_validate.code,
                &bt_for_validate.entry_mode,
                &bt_for_validate.template_source,
                &settings,
                &db_path,
            ) {
                Ok(()) => Ok("Custom template compiled successfully.".to_string()),
                Err(error) if error.starts_with("Typst is not installed or configured") => {
                    Ok(format!("Template saved but not validated: {}", error))
                }
                Err(error) => Err(db_err(error)),
            }
        }
    })
    .await?;
    run_db(state, move |conn, _| {
        db::save_bill_type(conn, &bill_type).map_err(db_err)?;
        let bill_types = db::list_bill_types(conn, true).map_err(db_err)?;
        Ok(Json(BillTypeSaveResponse {
            bill_types,
            validation_message,
        }))
    })
    .await
}

#[derive(Serialize)]
pub(super) struct BillTypeSaveResponse {
    bill_types: Vec<BillTypeConfig>,
    validation_message: String,
}

pub(super) async fn preview_bill_type_template(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    let db_path = state.current_db_path();
    let (bill_type, settings) = run_db(state, move |conn, _| {
        let bill_type = db::list_bill_types(conn, true)
            .map_err(db_err)?
            .into_iter()
            .find(|bill_type| bill_type.code.eq_ignore_ascii_case(&code))
            .ok_or_else(|| db_err(format!("Bill type '{}' not found.", code)))?;
        let settings = db::get_settings(conn).map_err(db_err)?;
        Ok((bill_type, settings))
    })
    .await?;
    let bytes = run_blocking(move || {
        generate_bill_type_template_preview(
            &bill_type.code,
            &bill_type.entry_mode,
            &bill_type.template_source,
            &settings,
            &db_path,
        )
        .map_err(db_err)
    })
    .await?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(
            header::CONTENT_DISPOSITION,
            "inline; filename=\"Bill_Type_Template_Preview.pdf\"",
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|error| internal_err(error.to_string()))
}

pub(super) async fn deactivate_bill_type(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
    Json(req): Json<DeactivateBillTypeRequest>,
) -> ApiResult<usize> {
    run_db(state, move |conn, _| {
        db::deactivate_bill_type(conn, &code, &req)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn delete_bill_type(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        db::delete_inactive_bill_type(conn, &code).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

pub(super) async fn get_emblem(State(state): State<Arc<AppState>>) -> Result<Response, (StatusCode, String)> {
    let db_path = state.current_db_path();
    let settings = run_db(state, |conn, _| db::get_settings(conn).map_err(db_err)).await?;
    let (ext, bytes) = run_blocking(move || {
        resolve_emblem_bytes(&settings, &db_path)
            .ok_or_else(|| (StatusCode::NOT_FOUND, "No emblem configured".to_string()))
    })
    .await?;
    let mime = match ext.as_str() {
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "image/png",
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| internal_err(e.to_string()))
}

pub(super) async fn upload_emblem(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<TextOutput> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("emblem.png");

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        if field.name() == Some("file") {
            if let Some(fname) = field.file_name() {
                file_name = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| db_err(format!("Failed reading emblem file: {}", e)))?;
            file_bytes = Some(data.to_vec());
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("No emblem file uploaded.".into()))?;
    let ext = PathBuf::from(&file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let safe_ext = match ext.as_str() {
        "png" | "svg" | "jpg" | "jpeg" => ext.as_str(),
        _ => return Err(db_err("Emblem must be PNG, SVG, or JPG.".into())),
    };

    let cur_path = state.current_db_path();
    let db_dir = cur_path
        .parent()
        .ok_or_else(|| internal_err("Invalid database path".into()))?;
    std::fs::create_dir_all(db_dir).map_err(|e| internal_err(e.to_string()))?;

    // Remove previous local emblem files so extension changes don't shadow the new upload
    for old_ext in ["png", "svg", "jpg", "jpeg"] {
        let p = db_dir.join(format!("emblem.{}", old_ext));
        if p.exists() {
            let _ = std::fs::remove_file(p);
        }
    }

    let dest = db_dir.join(format!("emblem.{}", safe_ext));
    std::fs::write(&dest, &bytes)
        .map_err(|e| internal_err(format!("Failed saving emblem: {}", e)))?;

    let dest_str = dest.display().to_string();
    {
        let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let mut settings = db::get_settings(&conn).map_err(db_err)?;
        settings.emblem_path = dest_str.clone();
        db::save_settings(&mut conn, &settings).map_err(db_err)?;
    }

    Ok(Json(TextOutput { result: dest_str }))
}

pub(super) async fn get_database_path(State(state): State<Arc<AppState>>) -> Json<TextOutput> {
    Json(TextOutput {
        result: state.current_db_path().display().to_string(),
    })
}

pub(super) async fn get_database_status(State(state): State<Arc<AppState>>) -> ApiResult<DatabaseStatus> {
    run_db(state, |conn, db_path| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let last_backup_date = db::get_last_backup_date(conn);
        let today = db::today_iso_date();
        Ok(Json(DatabaseStatus {
            db_path: db_path.display().to_string(),
            is_backed_up_today: last_backup_date == today,
            last_backup_date,
            auto_backup_dir: settings.auto_backup_dir,
        }))
    })
    .await
}

pub(super) async fn backup_database(
    State(state): State<Arc<AppState>>,
) -> Result<Response, (StatusCode, String)> {
    let bytes = run_db(state, |conn, _| {
        db::export_portable_backup_bytes(conn).map_err(internal_err)
    })
    .await?;
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    attachment_response(
        bytes,
        "application/octet-stream",
        &format!("wbifms_backup_{}.db", stamp),
    )
}

const BACKUP_BUNDLE_INSTRUCTIONS: &str = "\
WBIFMS DESKTOP APP — FULL BACKUP & RESTORE INSTRUCTIONS (WINDOWS & LINUX)
==========================================================================

This ZIP archive contains TWO parts of your office records:
  1. wbifms.db            -> Complete SQLite database (allotments, bills, FTOs, HOAs, statuses, history, settings)
  2. allotment_pdfs/      -> Every WBIFMS allotment PDF attached inside the software
  3. allotment_pdfs/manifest.json -> Index mapping allotment keys to PDF files

HOW TO RESTORE ON ANOTHER COMPUTER:

Method A — One-Click Restore Inside WBIFMS Desktop (Recommended):
  1. Install / open wbifms-desktop on the destination computer.
  2. Go to [F7] Settings & Backup.
  3. Under 'Portable Daily Backup & Restore', click 'Restore from Backup (.db / .zip)'.
  4. Choose this entire .zip file directly (no manual extraction required!).
  5. Both wbifms.db and every file in allotment_pdfs/ will be restored automatically
     after saving an automatic safety backup of the existing computer's database.

Method B — Manual Copy (If restoring before starting the app):
  1. Ensure wbifms-desktop.exe is completely closed (Quit from the system tray icon).
  2. Extract wbifms.db and the allotment_pdfs/ folder into the app data directory:
       - Windows: %LOCALAPPDATA%\\gov.wb\\wbifms-desktop\\data\\
       - Linux:   ~/.local/share/wbifms-desktop/
  3. Remove any old wbifms.db-wal or wbifms.db-shm files in that folder if present.
  4. Start wbifms-desktop — all bills, allotments, statuses, FTOs, and attached PDFs will be ready.
";

pub(super) async fn backup_database_bundle(
    State(state): State<Arc<AppState>>,
) -> Result<Response, (StatusCode, String)> {
    let (db_bytes, pdf_files, manifest_json) = run_db(state, |conn, db_path| {
        let db_bytes = db::export_portable_backup_bytes(conn).map_err(internal_err)?;
        let metas = db::list_allotment_pdfs(conn).map_err(db_err)?;
        let pdf_dir = db::allotment_pdfs_dir(db_path);
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for m in &metas {
            let p = pdf_dir.join(&m.stored_filename);
            if p.is_file() {
                if let Ok(bytes) = std::fs::read(&p) {
                    files.push((format!("allotment_pdfs/{}", m.stored_filename), bytes));
                }
            }
        }
        let manifest_json = serde_json::to_vec_pretty(&metas).map_err(|e| internal_err(e.to_string()))?;
        Ok((db_bytes, files, manifest_json))
    })
    .await?;

    let zip_bytes = run_blocking(move || {
        let mut entries: Vec<(&str, &[u8])> = Vec::with_capacity(pdf_files.len() + 3);
        entries.push(("wbifms.db", &db_bytes));
        entries.push(("RESTORE_INSTRUCTIONS.txt", BACKUP_BUNDLE_INSTRUCTIONS.as_bytes()));
        entries.push(("allotment_pdfs/manifest.json", &manifest_json));
        for (name, content) in &pdf_files {
            entries.push((name.as_str(), content.as_slice()));
        }
        build_zip_archive(&entries).map_err(internal_err)
    })
    .await?;

    let stamp = chrono::Local::now().format("%Y-%m-%d");
    attachment_response(
        zip_bytes,
        "application/zip",
        &format!("wbifms_full_backup_with_pdfs_{}.zip", stamp),
    )
}

pub(super) async fn run_backup_now(State(state): State<Arc<AppState>>) -> ApiResult<TextOutput> {
    run_db(state, |conn, _| {
        let path = db::run_daily_auto_backup(conn, true)
            .map_err(db_err)?
            .ok_or_else(|| {
                db_err("Configure an Auto-Backup Folder first, or use Download Backup (.db).".into())
            })?;
        Ok(Json(TextOutput { result: path }))
    })
    .await
}

pub(super) async fn restore_database(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<DatabaseRestoreSummary> {
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart upload error: {}", e)))?
    {
        if field.name() == Some("file") {
            let data = field
                .bytes()
                .await
                .map_err(|e| db_err(format!("Failed reading uploaded backup: {}", e)))?;
            file_bytes = Some(data.to_vec());
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("Please select a .db or .zip backup file.".into()))?;
    let (db_bytes, bundle_pdfs): (Vec<u8>, Vec<(String, Vec<u8>)>) = if bytes.starts_with(b"PK\x03\x04") {
        let entries = run_blocking(move || extract_zip_archive(&bytes).map_err(db_err)).await?;
        let mut found_db: Option<Vec<u8>> = None;
        let mut pdfs: Vec<(String, Vec<u8>)> = Vec::new();
        for (rel_path, content) in entries {
            let lower = rel_path.to_ascii_lowercase();
            if lower == "wbifms.db" || (!rel_path.contains('/') && lower.ends_with(".db")) {
                found_db = Some(content);
            } else if lower.starts_with("allotment_pdfs/") && lower.ends_with(".pdf") {
                if let Some(fname) = std::path::Path::new(&rel_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                {
                    pdfs.push((fname.to_string(), content));
                }
            }
        }
        let extracted_db = found_db.ok_or_else(|| {
            db_err("Uploaded .zip backup does not contain 'wbifms.db'.".into())
        })?;
        (extracted_db, pdfs)
    } else if bytes.starts_with(b"SQLite format 3\0") {
        (bytes, Vec::new())
    } else {
        return Err(db_err(
            "Selected file is neither a valid SQLite (.db) database nor a WBIFMS .zip backup bundle."
                .into(),
        ));
    };

    if !db_bytes.starts_with(b"SQLite format 3\0") {
        return Err(db_err("Extracted database file is not valid SQLite format.".into()));
    }

    let state_bg = state.clone();
    let (hoas_count, allotments_count, bills_count, pdfs_restored) = run_blocking(move || {
        let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
        let temp_upload = std::env::temp_dir().join(format!("wbifms_restore_{}.db", stamp));
        std::fs::write(&temp_upload, &db_bytes)
            .map_err(|e| internal_err(format!("Failed staging restore file: {}", e)))?;

        let validation = db::validate_backup_sqlite(&temp_upload);
        let (hoas_count, allotments_count, bills_count) = match validation {
            Ok(counts) => counts,
            Err(err) => {
                let _ = std::fs::remove_file(&temp_upload);
                return Err(db_err(err));
            }
        };

        let cur_db_path = state_bg.current_db_path();
        let pdfs_restored =
            swap_validated_sqlite_file(&state_bg, &temp_upload, &cur_db_path, &bundle_pdfs)?;
        Ok((hoas_count, allotments_count, bills_count, pdfs_restored))
    })
    .await?;

    Ok(Json(DatabaseRestoreSummary {
        hoas_count,
        allotments_count,
        bills_count,
        pdfs_restored,
        message: if pdfs_restored > 0 {
            format!(
                "Backup bundle restored cleanly ({} HOAs, {} Allotments, {} Bills, {} Allotment PDFs).",
                hoas_count, allotments_count, bills_count, pdfs_restored
            )
        } else {
            format!(
                "Database restored cleanly ({} HOAs, {} Allotments, {} Bills).",
                hoas_count, allotments_count, bills_count
            )
        },
    }))
}

pub(super) async fn delete_all_data(State(state): State<Arc<AppState>>) -> ApiResult<DeleteAllDataResult> {
    run_db(state, |conn, db_path| {
        db::delete_all_data_with_backup(conn, db_path)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn import_access_database(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<AccessImportSummary> {
    let mut hoa_csv: Option<Vec<u8>> = None;
    let mut bills_csv: Option<Vec<u8>> = None;
    let mut ben_csv: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart upload error: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        let data = field
            .bytes()
            .await
            .map_err(|e| db_err(format!("Failed reading uploaded CSV '{}': {}", name, e)))?;
        if data.is_empty() {
            continue;
        }
        match name.as_str() {
            "tbl_hoa" => hoa_csv = Some(data.to_vec()),
            "tbl_bills" => bills_csv = Some(data.to_vec()),
            "tbl_beneficiaries" => ben_csv = Some(data.to_vec()),
            _ => {}
        }
    }

    let bills_bytes =
        bills_csv.ok_or_else(|| db_err("Please select the exported tblBills CSV file.".into()))?;
    let ben_bytes = ben_csv
        .ok_or_else(|| db_err("Please select the exported tblBeneficiaries CSV file.".into()))?;

    run_db(state, move |conn, _| {
        import_access_csvs(conn, hoa_csv.as_deref(), &bills_bytes, &ben_bytes)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn import_access_file_handler(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<AccessImportSummary> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("database.accdb");

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart upload error: {}", e)))?
    {
        if field.name() == Some("file") {
            if let Some(fname) = field.file_name() {
                file_name = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| db_err(format!("Failed reading Access file: {}", e)))?;
            file_bytes = Some(data.to_vec());
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("Please select an .accdb or .mdb file.".into()))?;
    let ext = PathBuf::from(&file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("accdb")
        .to_ascii_lowercase();
    if ext != "accdb" && ext != "mdb" {
        return Err(db_err(
            "Only .accdb or .mdb Access database files are supported.".into(),
        ));
    }

    run_db(state, move |conn, _| {
        let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
        let temp_path = std::env::temp_dir().join(format!("wbifms_import_{}.{}", stamp, ext));
        std::fs::write(&temp_path, &bytes)
            .map_err(|e| internal_err(format!("Failed staging Access file: {}", e)))?;
        let res = import_access_file(conn, &temp_path);
        let _ = std::fs::remove_file(&temp_path);
        res.map(Json).map_err(db_err)
    })
    .await
}

// ---------------------------------------------------------------------------
// Google Drive API v3 Auto-Backup & Offline-First Sync Handlers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub(super) struct GdriveAuthStartReq {
    redirect_uri: String,
}

#[derive(Deserialize)]
pub(super) struct GdriveAuthCompleteReq {
    code_or_url: String,
}

#[derive(Deserialize)]
pub(super) struct GdriveCallbackQuery {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    error: String,
}

#[derive(Deserialize)]
pub(super) struct GdriveBackupReq {
    #[serde(default)]
    password: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct GdriveRestoreReq {
    #[serde(default)]
    file_id: Option<String>,
    #[serde(default)]
    encrypted: Option<bool>,
    #[serde(default)]
    password: Option<String>,
}

fn redact_gdrive_status_for_user(
    mut status: crate::gdrive::GdrivePublicStatus,
    user: Option<&axum::Extension<crate::auth::AuthUser>>,
) -> crate::gdrive::GdrivePublicStatus {
    let is_admin = user.map(|u| u.is_admin()).unwrap_or(false);
    if !is_admin {
        status.client_id.clear();
    }
    status
}

pub(super) async fn gdrive_status_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
) -> ApiResult<crate::gdrive::GdrivePublicStatus> {
    let base = state.base_data_dir.clone();
    if crate::supabase::is_enabled() {
        if let Some(axum::Extension(ref u)) = user {
            let local_cfg = crate::gdrive::load_config(&base);
            if local_cfg.client_id.trim().is_empty() || local_cfg.shared_folder_id.trim().is_empty() {
                if let Ok(remote) = crate::supabase::get_drive_config(&base).await {
                    crate::supabase::apply_remote_drive_config(&base, &u.role, &remote);
                }
            }
        }
    }
    let status = run_blocking(move || {
        let cfg = crate::gdrive::load_config(&base);
        Ok(crate::gdrive::public_status(&cfg))
    })
    .await?;
    Ok(Json(redact_gdrive_status_for_user(status, user.as_ref())))
}

pub(super) async fn gdrive_save_config_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(mut req): Json<crate::gdrive::SaveGdriveConfigRequest>,
) -> ApiResult<crate::gdrive::GdrivePublicStatus> {
    let is_admin = user.as_ref().map(|u| u.is_admin()).unwrap_or(false);
    let is_viewer = user.as_ref().map(|u| u.is_viewer()).unwrap_or(false);
    if is_viewer {
        req.scope = "drive.readonly".to_string();
        req.auto_backup_on_change = false;
    }
    let base = state.base_data_dir.clone();
    let sync_cid = req.client_id.clone();
    let sync_sec = req.client_secret.clone();
    let sync_folder = req.shared_folder_id.clone();
    let sync_enc = req.encrypt_cloud_backup;

    let status = run_blocking(move || {
        if !is_admin {
            let existing = crate::gdrive::load_config(&base);
            let req_cid = req.client_id.trim();
            if !req_cid.is_empty() && req_cid != existing.client_id.trim() {
                return Err((
                    StatusCode::FORBIDDEN,
                    "Only Admin accounts can view or edit Google OAuth Client ID or Client Secret."
                        .to_string(),
                ));
            }
            if req
                .client_secret
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            {
                return Err((
                    StatusCode::FORBIDDEN,
                    "Only Admin accounts can view or edit Google OAuth Client ID or Client Secret."
                        .to_string(),
                ));
            }
            req.client_id = existing.client_id;
            req.client_secret = None;
        }
        crate::gdrive::update_settings(&base, &req).map_err(db_err)
    })
    .await?;

    // Push Admin's Drive OAuth config to Supabase so all Viewers/Operators receive it automatically
    if is_admin && crate::supabase::is_enabled() {
        let folder_to_push = sync_folder
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                if !status.drive_folder_id.trim().is_empty() {
                    Some(status.drive_folder_id.as_str())
                } else {
                    None
                }
            });
        let _ = crate::supabase::set_drive_config(
            &state.base_data_dir,
            &sync_cid,
            sync_sec.as_deref(),
            folder_to_push,
            sync_enc,
        )
        .await;
    }

    Ok(Json(redact_gdrive_status_for_user(status, user.as_ref())))
}

pub(super) async fn gdrive_auth_start_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<GdriveAuthStartReq>,
) -> ApiResult<crate::gdrive::AuthStartResponse> {
    let base = state.base_data_dir.clone();
    let res = run_blocking(move || {
        let started = crate::gdrive::begin_oauth_flow(&base, &req.redirect_uri).map_err(db_err)?;
        #[cfg(not(target_os = "android"))]
        {
            let _ = open::that_detached(&started.auth_url);
        }
        Ok(started)
    })
    .await?;
    Ok(Json(res))
}

pub(super) async fn gdrive_oauth_callback_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<GdriveCallbackQuery>,
) -> Response {
    let html_page = |ok: bool, title: &str, msg: &str| {
        let color = if ok { "#0f766e" } else { "#b91c1c" };
        let body = format!(
            "<!doctype html><html><head><meta charset='utf-8'><title>{t}</title>\
            <style>body{{font-family:system-ui,sans-serif;background:#f1f5f9;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;}}\
            .card{{background:#fff;padding:28px 32px;border-radius:14px;box-shadow:0 10px 25px rgba(15,23,42,.1);max-width:440px;text-align:center;border-top:5px solid {c};}}\
            h2{{margin:0 0 10px;color:#0f172a;font-size:20px;}}p{{color:#475569;font-size:14px;line-height:1.5;margin:0;}}</style></head>\
            <body><div class='card'><h2>{t}</h2><p>{m}</p></div></body></html>",
            t = title,
            c = color,
            m = msg
        );
        Response::builder()
            .status(if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST })
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Body::from(body))
            .unwrap()
    };

    if !q.error.trim().is_empty() {
        return html_page(false, "Google Sign-In Cancelled", &format!("Google returned: {}", q.error));
    }
    if q.code.trim().is_empty() {
        return html_page(false, "Missing Code", "No authorization code was received from Google.");
    }
    match crate::gdrive::complete_oauth_flow(
        &state.base_data_dir,
        &q.code,
        if q.state.is_empty() { None } else { Some(q.state.as_str()) },
    )
    .await
    {
        Ok(st) => {
            let who = if st.account_email.is_empty() {
                "your Google account".to_string()
            } else {
                st.account_email
            };
            html_page(
                true,
                "Google Drive Connected",
                &format!(
                    "Connected to {}. You can close this browser tab and return to WBIFMS.",
                    who
                ),
            )
        }
        Err(e) => html_page(false, "Connection Failed", &e),
    }
}

pub(super) async fn gdrive_auth_complete_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(req): Json<GdriveAuthCompleteReq>,
) -> ApiResult<crate::gdrive::GdrivePublicStatus> {
    let (code, st) = crate::gdrive::parse_code_and_state(&req.code_or_url).map_err(db_err)?;
    let status = crate::gdrive::complete_oauth_flow(&state.base_data_dir, &code, st.as_deref())
        .await
        .map_err(db_err)?;
    Ok(Json(redact_gdrive_status_for_user(status, user.as_ref())))
}

pub(super) async fn gdrive_disconnect_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
) -> ApiResult<crate::gdrive::GdrivePublicStatus> {
    let base = state.base_data_dir.clone();
    let status = run_blocking(move || crate::gdrive::disconnect(&base).map_err(db_err)).await?;
    Ok(Json(redact_gdrive_status_for_user(status, user.as_ref())))
}

pub(super) async fn gdrive_snapshots_handler(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<crate::gdrive::CloudSnapshotInfo>> {
    let rows = crate::gdrive::list_cloud_snapshots(&state.base_data_dir)
        .await
        .map_err(db_err)?;
    Ok(Json(rows))
}

pub(super) async fn gdrive_backup_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(req): Json<GdriveBackupReq>,
) -> ApiResult<crate::gdrive::BackupUploadResponse> {
    let (db_bytes, db_path) = run_db(state.clone(), |conn, p| {
        let bytes = db::export_portable_backup_bytes(conn).map_err(db_err)?;
        Ok((bytes, p.to_path_buf()))
    })
    .await?;
    let res = crate::gdrive::upload_backup(
        &state.base_data_dir,
        &db_bytes,
        &db_path,
        req.password.as_deref(),
    )
    .await
    .map_err(db_err)?;
    let is_admin = user.as_ref().map(|u| u.is_admin()).unwrap_or(false);
    if is_admin && crate::supabase::is_enabled() {
        let cfg = crate::gdrive::load_config(&state.base_data_dir);
        if !cfg.drive_folder_id.trim().is_empty() {
            let _ = crate::supabase::set_drive_config(
                &state.base_data_dir,
                &cfg.client_id,
                None,
                Some(&cfg.drive_folder_id),
                cfg.encrypt_cloud_backup,
            )
            .await;
        }
    }
    Ok(Json(res))
}

async fn apply_downloaded_snapshot(
    state: Arc<AppState>,
    file_id: &str,
    encrypted: bool,
    password: Option<&str>,
    new_sha256: Option<String>,
    new_updated_at: Option<String>,
) -> Result<DatabaseRestoreSummary, (StatusCode, String)> {
    let (db_bytes, bundle_pdfs, profiles_json) =
        crate::gdrive::download_and_unpack_snapshot(&state.base_data_dir, file_id, encrypted, password)
            .await
            .map_err(db_err)?;

    let computed_sha = crate::gdrive::sha256_hex(&db_bytes);
    let state_bg = state.clone();
    let fid = file_id.to_string();
    let summary = run_blocking(move || {
        let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
        let temp_upload = std::env::temp_dir().join(format!("wbifms_gdrive_restore_{}.db", stamp));
        std::fs::write(&temp_upload, &db_bytes)
            .map_err(|e| internal_err(format!("Failed staging Drive DB: {}", e)))?;
        let (hoas_count, allotments_count, bills_count) = match db::validate_backup_sqlite(&temp_upload) {
            Ok(c) => c,
            Err(e) => {
                let _ = std::fs::remove_file(&temp_upload);
                return Err(db_err(e));
            }
        };
        let cur_db_path = state_bg.current_db_path();
        let pdfs_restored =
            swap_validated_sqlite_file(&state_bg, &temp_upload, &cur_db_path, &bundle_pdfs)?;
        if let Some(pjson) = profiles_json {
            let _ = crate::profiles::merge_remote_profiles_safely(
                &state_bg.base_data_dir,
                &state_bg.default_db_path,
                &pjson,
            );
        }
        let mut cfg = crate::gdrive::load_config(&state_bg.base_data_dir);
        cfg.last_synced_sha256 = new_sha256.unwrap_or(computed_sha);
        cfg.last_synced_at = new_updated_at.unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
        cfg.last_cloud_file_id = fid;
        let _ = crate::gdrive::save_config(&state_bg.base_data_dir, &cfg);

        Ok(DatabaseRestoreSummary {
            hoas_count,
            allotments_count,
            bills_count,
            pdfs_restored,
            message: format!(
                "Restored from Google Drive ({} HOAs, {} Allotments, {} Bills, {} PDFs).",
                hoas_count, allotments_count, bills_count, pdfs_restored
            ),
        })
    })
    .await?;
    Ok(summary)
}

pub(super) async fn gdrive_restore_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<GdriveRestoreReq>,
) -> ApiResult<DatabaseRestoreSummary> {
    let (file_id, encrypted, sha, updated_at) = if let Some(fid) = req.file_id.filter(|s| !s.trim().is_empty()) {
        (fid, req.encrypted.unwrap_or(false), None, None)
    } else {
        let (meta_opt, _, _, _, _) = crate::gdrive::fetch_remote_meta(&state.base_data_dir, 15)
            .await
            .map_err(db_err)?;
        let Some(meta) = meta_opt else {
            return Err(db_err("No WBIFMS backup found on Google Drive yet.".into()));
        };
        (meta.file_id, meta.encrypted, Some(meta.sha256), Some(meta.updated_at))
    };
    let summary = apply_downloaded_snapshot(
        state,
        &file_id,
        encrypted,
        req.password.as_deref(),
        sha,
        updated_at,
    )
    .await?;
    Ok(Json(summary))
}

pub(super) async fn gdrive_check_on_open_handler(
    State(state): State<Arc<AppState>>,
) -> ApiResult<crate::gdrive::SyncCheckResponse> {
    let cfg = crate::gdrive::load_config(&state.base_data_dir);
    let connected = !cfg.refresh_token.trim().is_empty() || !cfg.access_token.trim().is_empty();
    if !connected || !cfg.auto_fetch_on_open {
        return Ok(Json(crate::gdrive::SyncCheckResponse {
            state: "disabled".into(),
            message: String::new(),
            remote_meta: None,
        }));
    }

    // Short 4-second timeout so offline app startup is always instant.
    let meta_res = crate::gdrive::fetch_remote_meta(&state.base_data_dir, 4).await;
    let meta_opt = match meta_res {
        Ok((m, _, _, _, _)) => m,
        Err(err) => {
            return Ok(Json(crate::gdrive::SyncCheckResponse {
                state: "offline".into(),
                message: format!("Using local data (Google Drive unreachable: {})", err),
                remote_meta: None,
            }));
        }
    };
    let Some(remote_meta) = meta_opt else {
        return Ok(Json(crate::gdrive::SyncCheckResponse {
            state: "no_remote".into(),
            message: "No cloud backup on Google Drive yet.".into(),
            remote_meta: None,
        }));
    };

    let (local_sha, local_is_empty) = run_db(state.clone(), |conn, _| {
        let bytes = db::export_portable_backup_bytes(conn).map_err(db_err)?;
        let bills: i64 = conn
            .query_row("SELECT COUNT(*) FROM bills", [], |r| r.get(0))
            .unwrap_or(0);
        let allots: i64 = conn
            .query_row("SELECT COUNT(*) FROM allotments", [], |r| r.get(0))
            .unwrap_or(0);
        Ok((crate::gdrive::sha256_hex(&bytes), bills == 0 && allots == 0))
    })
    .await?;

    match crate::gdrive::decide_sync_action(
        &local_sha,
        &remote_meta.sha256,
        &cfg.last_synced_sha256,
        local_is_empty,
    ) {
        crate::gdrive::SyncDecision::UpToDate => Ok(Json(crate::gdrive::SyncCheckResponse {
            state: "up_to_date".into(),
            message: "Local data is up to date with Google Drive.".into(),
            remote_meta: Some(remote_meta),
        })),
        crate::gdrive::SyncDecision::Conflict => Ok(Json(crate::gdrive::SyncCheckResponse {
            state: "conflict".into(),
            message: "Both this device and Google Drive have new changes. Choose which copy to keep in Settings.".into(),
            remote_meta: Some(remote_meta),
        })),
        crate::gdrive::SyncDecision::FetchRemote => {
            if remote_meta.encrypted {
                return Ok(Json(crate::gdrive::SyncCheckResponse {
                    state: "needs_password".into(),
                    message: "A newer encrypted backup is available on Google Drive. Enter your password in Settings to restore it.".into(),
                    remote_meta: Some(remote_meta),
                }));
            }
            match apply_downloaded_snapshot(
                state,
                &remote_meta.file_id,
                false,
                None,
                Some(remote_meta.sha256.clone()),
                Some(remote_meta.updated_at.clone()),
            )
            .await
            {
                Ok(sum) => Ok(Json(crate::gdrive::SyncCheckResponse {
                    state: "fetched".into(),
                    message: sum.message,
                    remote_meta: Some(remote_meta),
                })),
                Err((_, e)) => Ok(Json(crate::gdrive::SyncCheckResponse {
                    state: "error".into(),
                    message: format!("Failed fetching Google Drive backup: {}", e),
                    remote_meta: Some(remote_meta),
                })),
            }
        }
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct UpdateCheckQuery {
    #[serde(default)]
    variant: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct UpdateCheckResponse {
    current_version: String,
    latest_version: String,
    update_available: bool,
    platform: String,
    variant: String,
    asset_name: String,
    asset_size_bytes: u64,
    download_url: String,
    release_url: String,
    published_at: String,
    release_notes: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let base = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
    let mut parts = base.split('.');
    let maj = parts.next()?.trim().parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").trim().parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").trim().parse::<u64>().ok()?;
    Some((maj, min, pat))
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => {
            let c = current.trim().trim_start_matches(['v', 'V']);
            let l = latest.trim().trim_start_matches(['v', 'V']);
            !l.is_empty() && l != c
        }
    }
}

fn normalize_variant(raw: Option<&str>) -> String {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "android" => "android".to_string(),
        "tauri" => "tauri".to_string(),
        "desktop" | "browser" => "desktop".to_string(),
        _ => {
            if cfg!(target_os = "android") {
                "android".to_string()
            } else {
                "desktop".to_string()
            }
        }
    }
}

fn select_update_asset<'a>(
    assets: &'a [GithubAsset],
    platform: &str,
    variant: &str,
) -> Option<&'a GithubAsset> {
    let find = |pred: &dyn Fn(&str) -> bool| assets.iter().find(|a| pred(&a.name.to_ascii_lowercase()));

    if variant == "android" || platform == "android" {
        return find(&|n| n.starts_with("wbifms_android_update_") && n.ends_with(".apk"))
            .or_else(|| find(&|n| n.starts_with("wbifms_android_") && n.ends_with(".apk")))
            .or_else(|| find(&|n| n.ends_with(".apk")));
    }

    if variant == "tauri" {
        if platform == "linux" {
            return find(&|n| n.ends_with(".appimage"))
                .or_else(|| find(&|n| n.ends_with(".deb")))
                .or_else(|| find(&|n| n.ends_with(".rpm")));
        }
        return find(&|n| n.starts_with("wbifms_tauri_update_") && n.ends_with(".exe"))
            .or_else(|| find(&|n| n.starts_with("wbifms_tauri_setup_") && n.ends_with(".exe")))
            .or_else(|| find(&|n| n.contains("tauri") && n.ends_with(".exe")));
    }

    // Standalone / Browser app
    if platform == "linux" {
        return find(&|n| n == "wbifms-desktop-linux-x64")
            .or_else(|| find(&|n| n.contains("linux")));
    }
    find(&|n| n.starts_with("wbifms_desktop_update_") && n.ends_with(".exe"))
        .or_else(|| find(&|n| n.starts_with("wbifms_desktop_setup_") && n.ends_with(".exe")))
        .or_else(|| find(&|n| n.contains("desktop") && n.ends_with(".exe")))
}

pub(super) async fn check_update_handler(
    Query(q): Query<UpdateCheckQuery>,
) -> ApiResult<UpdateCheckResponse> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let platform = std::env::consts::OS.to_string();
    let variant = normalize_variant(q.variant.as_deref());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(7))
        .build()
        .map_err(|e| internal_err(format!("HTTP client error: {}", e)))?;

    let resp = client
        .get("https://api.github.com/repos/madgod87/WBIFMS_DESKTOP_APP/releases/latest")
        .header(
            reqwest::header::USER_AGENT,
            format!("WBIFMS-Desktop-App/{}", current_version),
        )
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_GATEWAY,
                format!("Unable to check for updates (offline or network error): {}", e),
            )
        })?;

    if !resp.status().is_success() {
        let code = resp.status();
        return Err((
            StatusCode::BAD_GATEWAY,
            format!("GitHub release check returned HTTP {}.", code.as_u16()),
        ));
    }

    let release: GithubLatestRelease = resp.json().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            format!("Invalid release metadata from GitHub: {}", e),
        )
    })?;

    let latest_version = release.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(&current_version, &latest_version);
    let matched = select_update_asset(&release.assets, &platform, &variant);
    let release_url = if release.html_url.trim().is_empty() {
        format!(
            "https://github.com/madgod87/WBIFMS_DESKTOP_APP/releases/tag/{}",
            release.tag_name.trim()
        )
    } else {
        release.html_url
    };
    let (asset_name, asset_size_bytes, download_url) = match matched {
        Some(a) => (a.name.clone(), a.size, a.browser_download_url.clone()),
        None => (String::new(), 0, release_url.clone()),
    };
    let notes = release.body.trim().chars().take(600).collect::<String>();

    Ok(Json(UpdateCheckResponse {
        current_version,
        latest_version,
        update_available,
        platform,
        variant,
        asset_name,
        asset_size_bytes,
        download_url,
        release_url,
        published_at: release.published_at,
        release_notes: notes,
    }))
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn semver_comparison_and_asset_selection() {
        assert!(is_newer_version("1.7.3", "v1.7.4"));
        assert!(is_newer_version("1.7.9", "1.8.0"));
        assert!(!is_newer_version("1.7.4", "v1.7.4"));
        assert!(!is_newer_version("1.8.0", "1.7.9"));

        let assets = vec![
            GithubAsset {
                name: "WBIFMS_Android_v1.8.0.apk".into(),
                browser_download_url: "https://example.com/android-full".into(),
                size: 100,
            },
            GithubAsset {
                name: "WBIFMS_Android_Update_v1.8.0.apk".into(),
                browser_download_url: "https://example.com/android-update".into(),
                size: 90,
            },
            GithubAsset {
                name: "WBIFMS_Tauri_Update_v1.8.0.exe".into(),
                browser_download_url: "https://example.com/tauri-update".into(),
                size: 80,
            },
            GithubAsset {
                name: "WBIFMS_Desktop_Update_v1.8.0.exe".into(),
                browser_download_url: "https://example.com/desktop-update".into(),
                size: 70,
            },
            GithubAsset {
                name: "WBIFMS.Bill.Allotment.Manager_1.8.0_amd64.AppImage".into(),
                browser_download_url: "https://example.com/linux-appimage".into(),
                size: 60,
            },
            GithubAsset {
                name: "wbifms-desktop-linux-x64".into(),
                browser_download_url: "https://example.com/linux-bin".into(),
                size: 50,
            },
        ];

        assert_eq!(
            select_update_asset(&assets, "android", "android").unwrap().name,
            "WBIFMS_Android_Update_v1.8.0.apk"
        );
        assert_eq!(
            select_update_asset(&assets, "windows", "tauri").unwrap().name,
            "WBIFMS_Tauri_Update_v1.8.0.exe"
        );
        assert_eq!(
            select_update_asset(&assets, "linux", "tauri").unwrap().name,
            "WBIFMS.Bill.Allotment.Manager_1.8.0_amd64.AppImage"
        );
        assert_eq!(
            select_update_asset(&assets, "windows", "desktop").unwrap().name,
            "WBIFMS_Desktop_Update_v1.8.0.exe"
        );
        assert_eq!(
            select_update_asset(&assets, "linux", "desktop").unwrap().name,
            "wbifms-desktop-linux-x64"
        );
    }
}
