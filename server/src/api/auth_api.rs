use super::*;
use crate::auth::{
    authenticate, build_clear_session_cookie, build_session_cookie, change_password, count_users,
    create_session, create_user, delete_user, extract_cookie_token, get_user, list_users,
    remove_session, resolve_session_user_id, setup_initial_admin, update_user, AuthStatusResponse,
    AuthUser, ChangePasswordRequest, CreateUserRequest, LoginRequest, SetupAdminRequest,
    UpdateUserRequest,
};
use axum::Extension;

fn forbidden(msg: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::FORBIDDEN, msg.into())
}

fn unauthorized(msg: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::UNAUTHORIZED, msg.into())
}

fn is_public_api_path(method: &Method, path: &str) -> bool {
    matches!(
        (method, path),
        (&Method::GET, "/api/health")
            | (&Method::GET, "/api/auth/status")
            | (&Method::POST, "/api/auth/login")
            | (&Method::POST, "/api/auth/logout")
            | (&Method::POST, "/api/auth/setup")
            | (&Method::GET, "/api/gdrive/oauth/callback")
    )
}

fn is_viewer_allowed_post(path: &str) -> bool {
    matches!(
        path,
        "/api/export/report-pdf"
            | "/api/export/report-excel"
            | "/api/export/multi-section-pdf"
            | "/api/export/multi-sheet-excel"
            | "/api/export/filtered/closing-balance"
            | "/api/export/filtered/emd-beneficiaries"
            | "/api/export/filtered/pba-beneficiaries"
            | "/api/export/filtered/bill-deductions"
            | "/api/export/filtered/wbjit-mgnrega"
            | "/api/downloads/save-file"
            | "/api/gdrive/auth/start"
            | "/api/gdrive/auth/complete"
            | "/api/gdrive/disconnect"
            | "/api/gdrive/sync/check-on-open"
            | "/api/gdrive/restore"
    )
}

fn check_permission(user: &AuthUser, method: &Method, path: &str) -> Result<(), (StatusCode, String)> {
    // Self-session / read-only app metadata available to all authenticated users
    if matches!(
        (method, path),
        (&Method::GET, "/api/auth/me")
            | (&Method::GET, "/api/financial-years")
            | (&Method::GET, "/api/settings")
            | (&Method::GET, "/api/settings/emblem")
            | (&Method::GET, "/api/settings/typst-status")
            | (&Method::GET, "/api/bill-types")
            | (&Method::GET, "/api/database/status")
            | (&Method::GET, "/api/gdrive/status")
            | (&Method::GET, "/api/system/check-update")
            | (&Method::POST, "/api/gdrive/sync/check-on-open")
    ) {
        return Ok(());
    }

    // Admin-only user management endpoints
    if path == "/api/users" || path.starts_with("/api/users/") {
        if !user.is_admin() {
            return Err(forbidden(
                "Only Admin accounts can manage users, roles, passwords, or module access.",
            ));
        }
        return Ok(());
    }

    let is_mutation = matches!(
        *method,
        Method::POST | Method::PUT | Method::DELETE | Method::PATCH
    );

    // Viewer hard locks: NO edits/deletes/uploads, but view/export modules follow Admin-assigned F1-F10!
    if user.is_viewer() {
        // Bill Register (F5) exports/details: allowed only if Admin explicitly granted F5
        if (path == "/api/export/bill-register"
            || path == "/api/export/filtered/bill-register"
            || path == "/api/export/vbgramg-bills"
            || path == "/api/bills/file-movement-zip"
            || path == "/api/bills/rejected"
            || path == "/api/bills/detail"
            || path == "/api/bills/sanction-pdf"
            || path == "/api/bills/sanction-pdf/batch"
            || (path.starts_with("/api/bills/") && path.contains("/history")))
            && !user.has_module("F5")
        {
            return Err(forbidden(
                "Viewers are not permitted to open or download the Bill Register unless granted F5 by Admin.",
            ));
        }

        // Hidden-by-default modules: allowed read-only only if Admin explicitly granted them
        if path == "/api/hoas" && !user.has_module("F7") {
            return Err(forbidden("Module F7 (HOA Master) is not enabled for your account."));
        }
        if (path == "/api/vendors" || path.starts_with("/api/vendors/")) && !user.has_module("F10") {
            return Err(forbidden("Module F10 (Vendors Directory) is not enabled for your account."));
        }
        if path.starts_with("/api/bills/eb02/") && !user.has_module("F8") {
            return Err(forbidden("Module F8 (EB-02 Scanner) is not enabled for your account."));
        }
        if path.starts_with("/api/templates/excel/") && !user.has_module("F4") {
            return Err(forbidden("Module F4 (New Bill Entry) is not enabled for your account."));
        }

        // Never allow Google Drive backup upload for Viewers
        if path == "/api/gdrive/backup" {
            return Err(forbidden(
                "Viewers can only download backups from Google Drive (upload is blocked).",
            ));
        }

        // Allow Viewer to save Read-Only Drive settings (handler enforces drive.readonly scope)
        if *method == Method::PUT && path == "/api/gdrive/config" {
            if !user.has_module("F9") {
                return Err(forbidden("Module F9 (Settings) is not granted for your account."));
            }
            return Ok(());
        }

        // Allow Viewer to connect/fetch/restore/disconnect Drive in Read-Only mode or export permitted reports
        if is_mutation {
            let is_f5_readonly_post = *method == Method::POST
                && user.has_module("F5")
                && matches!(
                    path,
                    "/api/export/filtered/bill-register"
                        | "/api/export/vbgramg-bills"
                        | "/api/bills/file-movement-zip"
                        | "/api/bills/sanction-pdf"
                        | "/api/bills/sanction-pdf/batch"
                );
            if is_f5_readonly_post {
                return Ok(());
            }
            if *method == Method::POST && is_viewer_allowed_post(path) {
                if path.starts_with("/api/gdrive/") && !user.has_module("F9") {
                    return Err(forbidden("Module F9 (Settings) is not granted for your account."));
                }
                if path == "/api/export/filtered/closing-balance" && !user.has_module("F2") {
                    return Err(forbidden("Module F2 (Closing Balance) is not granted for your account."));
                }
                if (path.starts_with("/api/export/filtered/emd-")
                    || path.starts_with("/api/export/filtered/pba-")
                    || path.starts_with("/api/export/filtered/bill-deductions")
                    || path.starts_with("/api/export/filtered/wbjit-"))
                    && !user.has_module("F6")
                {
                    return Err(forbidden("Module F6 (Reports Center) is not granted for your account."));
                }
                return Ok(());
            }
            return Err(forbidden(
                "Viewer accounts are read-only and cannot modify, delete, or upload data.",
            ));
        }

        // Check permitted read-only downloads/snapshots for Viewer
        if path == "/api/gdrive/snapshots" && !user.has_module("F9") {
            return Err(forbidden("Module F9 (Settings) is not granted for your account."));
        }
        if path == "/api/database/backup"
            || path == "/api/database/backup-bundle"
            || path == "/api/database/path"
        {
            return Err(forbidden(
                "Direct database backup export is restricted for Viewer accounts.",
            ));
        }
    }

    // Granular F1-F10 module checks across all roles
    if path == "/api/dashboard/insights" && !user.has_module("F1") {
        return Err(forbidden("Access denied: Module F1 (Dashboard) is not assigned."));
    }
    if (path == "/api/dashboard"
        || path == "/api/export/closing-balance"
        || path == "/api/export/filtered/closing-balance")
        && !user.has_module("F2")
    {
        return Err(forbidden("Access denied: Module F2 (Closing Balance) is not assigned."));
    }
    if path.starts_with("/api/allotments") && !user.has_any_module(&["F1", "F2", "F3", "F4", "F5", "F6"]) {
        return Err(forbidden("Access denied: Module F3 (Allotment Importer) is not assigned."));
    }
    if path.starts_with("/api/allotments") && is_mutation && !user.has_module("F3") {
        return Err(forbidden("Access denied: Module F3 (Allotment Importer) is not assigned."));
    }
    if (path == "/api/bills" && *method == Method::POST)
        || path == "/api/bills/batch-excel"
        || path == "/api/bills/parse-emd-excel"
        || path == "/api/bills/parse-pba-excel"
        || path.starts_with("/api/templates/excel/")
    {
        if !user.has_module("F4") {
            return Err(forbidden("Access denied: Module F4 (New Bill Entry) is not assigned."));
        }
    }
    if path == "/api/bills" && *method == Method::GET {
        if !user.has_any_module(&["F1", "F2", "F5", "F6"]) {
            return Err(forbidden("Access denied: no permitted module can read bills."));
        }
    }
    if (path == "/api/export/bill-register"
        || path == "/api/export/filtered/bill-register"
        || path == "/api/export/vbgramg-bills"
        || path == "/api/bills/rejected"
        || path == "/api/bills/file-movement-zip"
        || path == "/api/bills/reassign-type"
        || path == "/api/bills/assign-allotment"
        || path == "/api/bills/bulk-status"
        || path == "/api/bills/import-vbgramg-excel"
        || (path.starts_with("/api/bills/") && (path.contains("/reject") || path.contains("/restore") || path.contains("/treasury"))))
        && !user.has_module("F5")
    {
        return Err(forbidden("Access denied: Module F5 (Bills Register) is not assigned."));
    }
    if (path.starts_with("/api/reports/")
        || path.starts_with("/api/export/emd-")
        || path.starts_with("/api/export/pba-")
        || path.starts_with("/api/export/bill-deductions")
        || path.starts_with("/api/export/wbjit-")
        || path.starts_with("/api/export/filtered/emd-")
        || path.starts_with("/api/export/filtered/pba-")
        || path.starts_with("/api/export/filtered/bill-deductions")
        || path.starts_with("/api/export/filtered/wbjit-")
        || path == "/api/export/audit-pack")
        && !user.has_module("F6")
    {
        return Err(forbidden("Access denied: Module F6 (Reports Center) is not assigned."));
    }
    if path == "/api/hoas" && is_mutation && !user.has_module("F7") {
        return Err(forbidden("Access denied: Module F7 (HOA Master) is not assigned."));
    }
    if path.starts_with("/api/bills/eb02/") && !user.has_module("F8") {
        return Err(forbidden("Access denied: Module F8 (EB-02 Scanner) is not assigned."));
    }
    if path.starts_with("/api/vendors") && !user.has_module("F10") {
        return Err(forbidden("Access denied: Module F10 (Vendors Directory) is not assigned."));
    }
    if (path == "/api/settings" && is_mutation)
        || (path == "/api/settings/emblem" && is_mutation)
        || (path.starts_with("/api/bill-types") && is_mutation)
        || (path.starts_with("/api/database/") && path != "/api/database/status")
        || path.starts_with("/api/profiles")
        || (path.starts_with("/api/gdrive/") && path != "/api/gdrive/status" && path != "/api/gdrive/sync/check-on-open" && path != "/api/gdrive/oauth/callback")
    {
        if !user.has_module("F9") {
            return Err(forbidden("Access denied: Module F9 (Settings & Backup) is not assigned."));
        }
    }

    Ok(())
}

pub(super) async fn auth_rbac_middleware(
    State(state): State<Arc<AppState>>,
    mut req: Request,
    next: Next,
) -> Result<Response, (StatusCode, String)> {
    let path = req.uri().path().to_string();
    if !path.starts_with("/api/") {
        return Ok(next.run(req).await);
    }
    let method = req.method().clone();
    if is_public_api_path(&method, &path) {
        return Ok(next.run(req).await);
    }

    // Check bearer token or HttpOnly session cookie
    let header_token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").map(|t| t.trim().to_string()));
    let cookie_token = extract_cookie_token(
        req.headers()
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok()),
    );
    let token_opt = header_token.or(cookie_token);

    let state_clone = state.clone();
    let auth_res = run_read_db(state_clone, move |conn| {
        let user_count = count_users(conn).map_err(internal_err)?;
        if user_count == 0 {
            return Ok(Some(AuthUser::bootstrap_admin()));
        }
        let Some(tok) = token_opt else {
            return Ok(None);
        };
        let Some(uid) = resolve_session_user_id(&tok) else {
            return Ok(None);
        };
        let user = get_user(conn, &uid).map_err(internal_err)?;
        Ok(user.filter(|u| u.active))
    })
    .await?;

    let Some(user) = auth_res else {
        return Err(unauthorized("Please sign in to access WBIFMS."));
    };

    check_permission(&user, &method, &path)?;
    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}

pub(super) async fn auth_status_handler(
    State(state): State<Arc<AppState>>,
    req: Request,
) -> ApiResult<AuthStatusResponse> {
    let cookie_token = extract_cookie_token(
        req.headers()
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok()),
    );
    let base_dir = state.base_data_dir.clone();
    let remote_needs_setup = if crate::supabase::is_enabled() {
        crate::supabase::needs_setup(&base_dir).await.ok()
    } else {
        None
    };

    let resp = run_read_db(state, move |conn| {
        let user_count = count_users(conn).map_err(internal_err)?;
        let effective_needs_setup = match remote_needs_setup {
            Some(v) => v,
            None => user_count == 0,
        };
        let user = cookie_token
            .and_then(|t| resolve_session_user_id(&t))
            .and_then(|uid| get_user(conn, &uid).ok().flatten())
            .filter(|u| u.active)
            .map(|mut u| {
                if !u.is_admin() {
                    u.gdrive_client_id.clear();
                }
                u
            });
        Ok(AuthStatusResponse {
            needs_setup: effective_needs_setup,
            authenticated: user.is_some(),
            user,
            user_count,
        })
    })
    .await?;
    Ok(Json(resp))
}

pub(super) async fn auth_setup_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SetupAdminRequest>,
) -> Result<Response, (StatusCode, String)> {
    let base_dir = state.base_data_dir.clone();
    let user = if crate::supabase::is_enabled() {
        match crate::supabase::setup_initial_admin(
            &base_dir,
            &req.user_id,
            &req.display_name,
            &req.email,
            &req.password,
        )
        .await
        {
            Ok(remote_admin) => {
                let pw = req.password.clone();
                run_db(state.clone(), move |conn, _| {
                    crate::auth::upsert_cached_user_from_remote(conn, &remote_admin, Some(&pw))
                        .map_err(db_err)
                })
                .await?
            }
            Err(e) if !e.is_network() => {
                return Err(db_err(e.message().to_string()));
            }
            Err(_) => {
                // Offline fallback
                run_db(state.clone(), move |conn, _| {
                    setup_initial_admin(conn, &req).map_err(db_err)
                })
                .await?
            }
        }
    } else {
        run_db(state, move |conn, _| {
            setup_initial_admin(conn, &req).map_err(db_err)
        })
        .await?
    };

    let token = create_session(&user.user_id);
    let body = serde_json::to_vec(&serde_json::json!({ "user": user }))
        .map_err(|e| internal_err(e.to_string()))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::SET_COOKIE, build_session_cookie(&token))
        .body(Body::from(body))
        .map_err(|e| internal_err(e.to_string()))
}

pub(super) async fn auth_login_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Response, (StatusCode, String)> {
    let base_dir = state.base_data_dir.clone();
    let (user, seed) = if crate::supabase::is_enabled() {
        match crate::supabase::sign_in(&base_dir, &req.user_id, &req.password).await {
            Ok((remote_user, remote_drive_opt)) => {
                if let Some(ref rd) = remote_drive_opt {
                    crate::supabase::apply_remote_drive_config(&base_dir, &remote_user.role, rd);
                }
                let pw = req.password.clone();
                let u = run_db(state.clone(), move |conn, _| {
                    let cached = crate::auth::upsert_cached_user_from_remote(
                        conn,
                        &remote_user,
                        Some(&pw),
                    )
                    .map_err(db_err)?;
                    let s = crate::auth::get_user_gdrive_seed(conn, &cached.user_id);
                    Ok((cached, s))
                })
                .await?;
                u
            }
            Err(e) if !e.is_network() => {
                return Err((StatusCode::UNAUTHORIZED, e.message().to_string()));
            }
            Err(_) => {
                // Offline fallback to cached local SQLite credentials
                run_db(state.clone(), move |conn, _| {
                    let u = authenticate(conn, &req.user_id, &req.password)
                        .map_err(|err| (StatusCode::UNAUTHORIZED, err))?;
                    let s = crate::auth::get_user_gdrive_seed(conn, &u.user_id);
                    Ok((u, s))
                })
                .await?
            }
        }
    } else {
        run_db(state, move |conn, _| {
            let u = authenticate(conn, &req.user_id, &req.password)
                .map_err(|e| (StatusCode::UNAUTHORIZED, e))?;
            let s = crate::auth::get_user_gdrive_seed(conn, &u.user_id);
            Ok((u, s))
        })
        .await?
    };

    if let Some(ref s) = seed {
        crate::auth::apply_user_gdrive_seed(&base_dir, &user.role, s);
    }
    if user.is_viewer() {
        let mut cfg = crate::gdrive::load_config(&base_dir);
        if cfg.scope != "drive.readonly" || cfg.auto_backup_on_change {
            cfg.scope = "drive.readonly".to_string();
            cfg.auto_backup_on_change = false;
            let _ = crate::gdrive::save_config(&base_dir, &cfg);
        }
    }
    let mut public_user = user.clone();
    if !public_user.is_admin() {
        public_user.gdrive_client_id.clear();
    }
    let token = create_session(&user.user_id);
    let body = serde_json::to_vec(&serde_json::json!({ "user": public_user }))
        .map_err(|e| internal_err(e.to_string()))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::SET_COOKIE, build_session_cookie(&token))
        .body(Body::from(body))
        .map_err(|e| internal_err(e.to_string()))
}

pub(super) async fn auth_logout_handler(
    State(state): State<Arc<AppState>>,
    req: Request,
) -> Response {
    if let Some(tok) = extract_cookie_token(
        req.headers()
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok()),
    ) {
        remove_session(&tok);
    }
    if crate::supabase::is_enabled() {
        crate::supabase::clear_session(&state.base_data_dir);
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::SET_COOKIE, build_clear_session_cookie())
        .body(Body::from(r#"{"ok":true}"#))
        .unwrap()
}

pub(super) async fn auth_me_handler(Extension(mut user): Extension<AuthUser>) -> ApiResult<AuthUser> {
    if !user.is_admin() {
        user.gdrive_client_id.clear();
    }
    Ok(Json(user))
}

pub(super) async fn list_users_handler(
    State(state): State<Arc<AppState>>,
    Extension(actor): Extension<AuthUser>,
) -> ApiResult<Vec<AuthUser>> {
    if crate::supabase::is_enabled() {
        if let Ok(remote_rows) = crate::supabase::list_users(&state.base_data_dir).await {
            let actor_lower = actor.user_id.to_ascii_lowercase();
            let synced = run_db(state.clone(), move |conn, _| {
                let remote_ids: std::collections::HashSet<String> = remote_rows
                    .iter()
                    .map(|ru| ru.user_id.to_ascii_lowercase())
                    .collect();
                for ru in &remote_rows {
                    let _ = crate::auth::upsert_cached_user_from_remote(conn, ru, None);
                }
                if !remote_ids.is_empty() {
                    if let Ok(local_rows) = list_users(conn) {
                        for lu in local_rows {
                            let lower = lu.user_id.to_ascii_lowercase();
                            if lower != actor_lower && !remote_ids.contains(&lower) {
                                let _ = conn.execute(
                                    "DELETE FROM users WHERE LOWER(user_id) = LOWER(?1)",
                                    rusqlite::params![lu.user_id],
                                );
                                crate::auth::invalidate_user_sessions(&lu.user_id);
                            }
                        }
                    }
                }
                list_users(conn).map_err(internal_err)
            })
            .await?;
            return Ok(Json(synced));
        }
    }
    let rows = run_read_db(state, |conn| list_users(conn).map_err(internal_err)).await?;
    Ok(Json(rows))
}

pub(super) async fn create_user_handler(
    State(state): State<Arc<AppState>>,
    Extension(actor): Extension<AuthUser>,
    Json(req): Json<CreateUserRequest>,
) -> ApiResult<AuthUser> {
    let actor_id = actor.user_id.clone();
    if crate::supabase::is_enabled() {
        let user_id = crate::auth::sanitize_user_id(&req.user_id).map_err(db_err)?;
        let role = crate::auth::normalize_role(&req.role).map_err(db_err)?;
        let raw_mods = req
            .allowed_modules
            .clone()
            .unwrap_or_else(|| crate::auth::default_modules_for_role(role));
        let mods = crate::auth::compute_effective_modules(role, &raw_mods);
        let email = crate::auth::sanitize_email(req.email.as_deref().unwrap_or(""))
            .map_err(db_err)?;
        let display_name = if req.display_name.trim().is_empty() {
            user_id.clone()
        } else {
            req.display_name.trim().to_string()
        };
        let remote_u = crate::supabase::create_user(
            &state.base_data_dir,
            &user_id,
            &display_name,
            &email,
            &req.password,
            role,
            &mods,
        )
        .await
        .map_err(|e| db_err(e.message().to_string()))?;

        let pw = req.password.clone();
        let user = run_db(state, move |conn, _| {
            let cached = crate::auth::upsert_cached_user_from_remote(conn, &remote_u, Some(&pw))
                .map_err(db_err)?;
            // Preserve optional per-user Drive seed locally if Admin provided any
            if req.gdrive_client_id.is_some()
                || req.gdrive_client_secret.is_some()
                || req.gdrive_shared_folder_id.is_some()
            {
                let patch = UpdateUserRequest {
                    display_name: None,
                    email: None,
                    role: None,
                    allowed_modules: None,
                    active: None,
                    gdrive_client_id: req.gdrive_client_id.clone(),
                    gdrive_client_secret: req.gdrive_client_secret.clone(),
                    gdrive_shared_folder_id: req.gdrive_shared_folder_id.clone(),
                };
                return update_user(conn, &cached.user_id, &patch, &actor_id).map_err(db_err);
            }
            Ok(cached)
        })
        .await?;
        return Ok(Json(user));
    }

    let user = run_db(state, move |conn, _| {
        create_user(conn, &req, &actor_id).map_err(db_err)
    })
    .await?;
    Ok(Json(user))
}

pub(super) async fn update_user_handler(
    State(state): State<Arc<AppState>>,
    Extension(actor): Extension<AuthUser>,
    Path(target_id): Path<String>,
    Json(req): Json<UpdateUserRequest>,
) -> ApiResult<AuthUser> {
    let actor_id = actor.user_id.clone();
    if crate::supabase::is_enabled() {
        let email_opt = match req.email.as_deref() {
            Some(e) => Some(crate::auth::sanitize_email(e).map_err(db_err)?),
            None => None,
        };
        let role_opt = match req.role.as_deref() {
            Some(r) => Some(crate::auth::normalize_role(r).map_err(db_err)?.to_string()),
            None => None,
        };
        let mods_opt = req
            .allowed_modules
            .as_ref()
            .map(|m| crate::auth::sanitize_modules(m));
        let remote_u = crate::supabase::update_user(
            &state.base_data_dir,
            &target_id,
            req.display_name.as_deref(),
            email_opt.as_deref(),
            role_opt.as_deref(),
            mods_opt.as_deref(),
            req.active,
        )
        .await
        .map_err(|e| {
            let msg = e.message();
            if msg.to_ascii_lowercase().contains("auth_user_id is required") {
                db_err("This user only existed locally (created before Supabase sync). Delete it and re-create it under 'Add New User' with a password to sync it to Supabase.".to_string())
            } else {
                db_err(msg.to_string())
            }
        })?;

        let user = run_db(state, move |conn, _| {
            let cached = crate::auth::upsert_cached_user_from_remote(conn, &remote_u, None)
                .map_err(db_err)?;
            if !cached.active {
                crate::auth::invalidate_user_sessions(&cached.user_id);
            }
            if req.gdrive_client_id.is_some()
                || req.gdrive_client_secret.is_some()
                || req.gdrive_shared_folder_id.is_some()
            {
                let patch = UpdateUserRequest {
                    display_name: None,
                    email: None,
                    role: None,
                    allowed_modules: None,
                    active: None,
                    gdrive_client_id: req.gdrive_client_id.clone(),
                    gdrive_client_secret: req.gdrive_client_secret.clone(),
                    gdrive_shared_folder_id: req.gdrive_shared_folder_id.clone(),
                };
                return update_user(conn, &cached.user_id, &patch, &actor_id).map_err(db_err);
            }
            Ok(cached)
        })
        .await?;
        return Ok(Json(user));
    }

    let user = run_db(state, move |conn, _| {
        update_user(conn, &target_id, &req, &actor_id).map_err(db_err)
    })
    .await?;
    Ok(Json(user))
}

pub(super) async fn change_user_password_handler(
    State(state): State<Arc<AppState>>,
    Extension(actor): Extension<AuthUser>,
    Path(target_id): Path<String>,
    Json(req): Json<ChangePasswordRequest>,
) -> ApiResult<serde_json::Value> {
    let actor_id = actor.user_id.clone();
    if crate::supabase::is_enabled() {
        crate::supabase::change_password(&state.base_data_dir, &target_id, &req.new_password)
            .await
            .map_err(|e| {
                let msg = e.message();
                if msg.to_ascii_lowercase().contains("user not found") {
                    db_err("This user only existed locally (created before Supabase sync). Delete it and re-create it under 'Add New User' to enable cloud login.".to_string())
                } else {
                    db_err(msg.to_string())
                }
            })?;
    }
    run_db(state, move |conn, _| {
        if get_user(conn, &target_id).ok().flatten().is_some() {
            change_password(conn, &target_id, &req.new_password, &actor_id).map_err(db_err)?;
        } else {
            crate::auth::invalidate_user_sessions(&target_id);
        }
        Ok(())
    })
    .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub(super) async fn delete_user_handler(
    State(state): State<Arc<AppState>>,
    Extension(actor): Extension<AuthUser>,
    Path(target_id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let actor_id = actor.user_id.clone();
    if crate::supabase::is_enabled() {
        if let Err(e) = crate::supabase::delete_user(&state.base_data_dir, &target_id).await {
            if !e.message().to_ascii_lowercase().contains("user not found") {
                return Err(db_err(e.message().to_string()));
            }
        }
    }
    run_db(state, move |conn, _| {
        if get_user(conn, &target_id).ok().flatten().is_some() {
            delete_user(conn, &target_id, &actor_id).map_err(db_err)?;
        } else {
            crate::auth::invalidate_user_sessions(&target_id);
        }
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Method, Request, StatusCode};
    use tower::ServiceExt;

    fn extract_cookie_value(resp: &Response) -> String {
        let sc = resp
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        sc.split(';').next().unwrap().to_string()
    }

    #[tokio::test]
    async fn auth_rbac_enforces_admin_operator_viewer_and_bill_register_block() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_auth_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(1)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let conn = db::open_and_init_db(&db_path).unwrap();
        let state = Arc::new(AppState {
            db: std::sync::Mutex::new(conn),
            read_db: std::sync::Mutex::new(None),
            db_path: std::sync::Mutex::new(db_path.clone()),
            base_data_dir: dir.clone(),
            default_db_path: db_path,
        });
        let app = build_router(state);

        // 1. Setup initial admin
        let setup_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/auth/setup")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"user_id":"admin_t","display_name":"Admin","password":"password123"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(setup_resp.status(), StatusCode::OK);
        let admin_cookie = extract_cookie_value(&setup_resp);

        // 2. Unauthenticated protected route -> 401
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/financial-years")
                    .header(header::HOST, "127.0.0.1:18475")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 3. Admin creates viewer & operator
        let c_view = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/users")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"user_id":"viewer_t","display_name":"Viewer","password":"password123","role":"viewer"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(c_view.status(), StatusCode::OK);

        let c_op = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/users")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"user_id":"op_t","display_name":"Operator","password":"password123","role":"operator","allowed_modules":["F1","F2","F3","F4","F5","F6","F9"]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(c_op.status(), StatusCode::OK);

        // Login viewer
        let v_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/auth/login")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"user_id":"viewer_t","password":"password123"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v_login.status(), StatusCode::OK);
        let viewer_cookie = extract_cookie_value(&v_login);

        // Viewer blocked from Bill Register, HOA Master, Vendors, Backup upload, Users
        for (method, uri, body) in [
            (Method::GET, "/api/export/bill-register", ""),
            (Method::POST, "/api/export/filtered/bill-register", "{}"),
            (
                Method::POST,
                "/api/export/report-pdf",
                r#"{"filename_prefix":"Bill_Register","title":"Bills Register Report","subtitle":"","landscape":true,"style":"classic","columns":[],"rows":[]}"#,
            ),
            (Method::GET, "/api/hoas", ""),
            (Method::GET, "/api/vendors", ""),
            (Method::POST, "/api/gdrive/backup", "{}"),
            (Method::GET, "/api/users", ""),
        ] {
            let r = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(uri)
                        .header(header::HOST, "127.0.0.1:18475")
                        .header(header::COOKIE, &viewer_cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(body))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::FORBIDDEN, "expected 403 for viewer on {}", uri);
        }

        // Viewer allowed on Dashboard (F2)
        let v_dash = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/dashboard")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &viewer_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v_dash.status(), StatusCode::OK);

        // Login operator: blocked from /api/users, blocked from revoked F10 vendors, allowed on F4/F5
        let o_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/auth/login")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"user_id":"op_t","password":"password123"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(o_login.status(), StatusCode::OK);
        let op_cookie = extract_cookie_value(&o_login);

        let o_users = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/users")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &op_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(o_users.status(), StatusCode::FORBIDDEN);

        let o_vendors = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/vendors")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &op_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(o_vendors.status(), StatusCode::FORBIDDEN);

        // Admin grants F5 (Bill Register) to viewer_t -> viewer can now export Bill Register read-only!
        let grant_f5 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/api/users/viewer_t")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"allowed_modules":["F1","F2","F3","F5","F6","F9"]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(grant_f5.status(), StatusCode::OK);

        let v_bill_reg_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/export/bill-register")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &viewer_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v_bill_reg_ok.status(), StatusCode::OK);

        let v_still_no_upload = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/gdrive/backup")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &viewer_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v_still_no_upload.status(), StatusCode::FORBIDDEN);

        // Admin configures Google OAuth Client ID & Secret
        let a_gd_save = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/api/gdrive/config")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &admin_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"client_id":"TEST-CLIENT-ID.apps.googleusercontent.com","client_secret":"TOP-SECRET","scope":"drive.file","auto_fetch_on_open":true,"auto_backup_on_change":true,"encrypt_cloud_backup":false,"keep_snapshots":5,"shared_folder_id":"FOLD123"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(a_gd_save.status(), StatusCode::OK);
        let a_gd_body = axum::body::to_bytes(a_gd_save.into_body(), usize::MAX).await.unwrap();
        let a_gd_json: serde_json::Value = serde_json::from_slice(&a_gd_body).unwrap();
        assert_eq!(a_gd_json["client_id"], "TEST-CLIENT-ID.apps.googleusercontent.com");
        assert_eq!(a_gd_json["has_client_secret"], true);

        // Viewer & Operator cannot see client_id in /api/gdrive/status
        for cookie in [&viewer_cookie, &op_cookie] {
            let st_res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::GET)
                        .uri("/api/gdrive/status")
                        .header(header::HOST, "127.0.0.1:18475")
                        .header(header::COOKIE, cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(st_res.status(), StatusCode::OK);
            let st_body = axum::body::to_bytes(st_res.into_body(), usize::MAX).await.unwrap();
            let st_json: serde_json::Value = serde_json::from_slice(&st_body).unwrap();
            assert_eq!(st_json["configured"], true);
            assert_eq!(st_json["client_id"], "");

            // Cannot overwrite Client ID
            let bad_cid = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::PUT)
                        .uri("/api/gdrive/config")
                        .header(header::HOST, "127.0.0.1:18475")
                        .header(header::COOKIE, cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            r#"{"client_id":"EVIL.apps.googleusercontent.com","scope":"drive.readonly","auto_fetch_on_open":true,"auto_backup_on_change":false,"encrypt_cloud_backup":false,"keep_snapshots":5}"#,
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bad_cid.status(), StatusCode::FORBIDDEN);

            // Cannot overwrite Client Secret
            let bad_sec = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::PUT)
                        .uri("/api/gdrive/config")
                        .header(header::HOST, "127.0.0.1:18475")
                        .header(header::COOKIE, cookie)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            r#"{"client_id":"","client_secret":"NEW-SECRET","scope":"drive.readonly","auto_fetch_on_open":true,"auto_backup_on_change":false,"encrypt_cloud_backup":false,"keep_snapshots":5}"#,
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(bad_sec.status(), StatusCode::FORBIDDEN);
        }

        // Viewer saving non-OAuth flags with blank client_id preserves Admin's OAuth credentials
        let v_save_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/api/gdrive/config")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &viewer_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"client_id":"","scope":"drive.file","auto_fetch_on_open":true,"auto_backup_on_change":true,"encrypt_cloud_backup":false,"keep_snapshots":5,"shared_folder_id":"FOLD123"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(v_save_ok.status(), StatusCode::OK);
        let v_save_body = axum::body::to_bytes(v_save_ok.into_body(), usize::MAX).await.unwrap();
        let v_save_json: serde_json::Value = serde_json::from_slice(&v_save_body).unwrap();
        assert_eq!(v_save_json["client_id"], "");
        assert_eq!(v_save_json["scope"], "drive.readonly");
        assert_eq!(v_save_json["auto_backup_on_change"], false);

        // Verify Admin still sees original Client ID & Secret preserved
        let a_gd_check = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/gdrive/status")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let a_chk_body = axum::body::to_bytes(a_gd_check.into_body(), usize::MAX).await.unwrap();
        let a_chk_json: serde_json::Value = serde_json::from_slice(&a_chk_body).unwrap();
        assert_eq!(a_chk_json["client_id"], "TEST-CLIENT-ID.apps.googleusercontent.com");
        assert_eq!(a_chk_json["has_client_secret"], true);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
