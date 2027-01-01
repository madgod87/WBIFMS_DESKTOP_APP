use crate::access_import::{import_access_csvs, import_access_file};
use crate::bill_excel::{
    import_standard_batch_excel, parse_emd_excel_with_deductions, parse_pba_excel_with_deductions,
    sample_batch_excel_for_bill_type, sample_emd_rows_excel, sample_pba_rows_excel,
    sync_vbgramg_fto_excel,
};
use crate::db;
use crate::excel_export::{
    export_bill_deductions_bytes, export_bill_register_bytes, export_closing_balance_bytes,
    export_dynamic_report_excel_bytes, export_emd_beneficiaries_bytes,
    export_multi_sheet_excel_bytes, export_pba_beneficiaries_bytes,
    export_vbgramg_bills_excel_bytes, export_wbjit_mgnrega_bytes,
};
use crate::models::{
    AccessImportSummary, AllotmentImportSummary, AllotmentRecord, AppSettings,
    AssignAllotmentRequest, BatchBillImportSummary, BillAuditEvent, BillDeductionsReportRow,
    BillDetail, BillSummary, BillTypeConfig, BulkUpdateBillStatusRequest, CreateBillRequest,
    DashboardInsightsResponse, DashboardStats, DatabaseRestoreSummary, DatabaseStatus,
    DeactivateBillTypeRequest, DeleteAllDataResult, Eb02CommitRequest, Eb02CommitSummary,
    Eb02PreviewResponse, Eb02ReconcileRequest, Eb02ReconcileSummary,
    EmdBeneficiaryReportRow, ExcelRowsParseResult, GlobalSearchResult, HoaClosingBalance,
    HoaMaster, ManualAllotmentInput, MultiSectionReportRequest, ParsedAllotmentRow,
    PbaBeneficiaryReportRow, PdfParsePreview, ReportExcelRequest, ReportPdfRequest,
    SanctionPdfResult, TypstStatus,
    UpdateAllotmentRequest, UpdateBillRequest, VbgramgFtoSyncSummary,
    VbgramgGpAllotmentExpReport, VbgramgGpStatusReport, WbjitMgnregaReport,
};
use crate::pdf_parser::{parse_allotment_csv, parse_wbifms_pdf, sanitize_hoa};
use crate::report_pdf::{generate_multi_section_pdf_bytes, generate_report_pdf_bytes};
use crate::rupees_to_words::rupees_to_words;
use crate::sanction_pdf::{
    detect_typst_status, generate_batch_sanction_pdf_bytes_with_templates,
    generate_bill_type_template_preview, generate_sanction_order_pdf_bytes_with_templates,
    resolve_emblem_bytes, sanitize_windows_name, validate_bill_type_template,
};
use crate::zip_bundle::{build_zip_archive, extract_zip_archive};
use crate::AppState;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{header, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(RustEmbed)]
#[folder = "../dist"]
struct FrontendAssets;

type ApiResult<T> = Result<Json<T>, (StatusCode, String)>;

fn db_err(msg: String) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, msg)
}

fn internal_err(msg: String) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, msg)
}

async fn run_db<F, T>(state: Arc<AppState>, f: F) -> Result<T, (StatusCode, String)>
where
    F: FnOnce(&mut rusqlite::Connection, &std::path::Path) -> Result<T, (StatusCode, String)>
        + Send
        + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let cur_path = state.current_db_path();
        f(&mut conn, &cur_path)
    })
    .await
    .map_err(|e| internal_err(format!("Worker thread failed: {}", e)))?
}

async fn run_read_db<F, T>(state: Arc<AppState>, f: F) -> Result<T, (StatusCode, String)>
where
    F: FnOnce(&rusqlite::Connection) -> Result<T, (StatusCode, String)> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        if let Ok(guard) = state.read_db.lock() {
            if let Some(rc) = guard.as_ref() {
                return f(rc);
            }
        }
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        f(&conn)
    })
    .await
    .map_err(|e| internal_err(format!("Worker thread failed: {}", e)))?
}

async fn run_blocking<F, T>(f: F) -> Result<T, (StatusCode, String)>
where
    F: FnOnce() -> Result<T, (StatusCode, String)> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| internal_err(format!("Worker thread failed: {}", e)))?
}

fn is_local_host_value(raw: &str) -> bool {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return false;
    }
    let host_only = if trimmed.starts_with('[') {
        trimmed
            .split(']')
            .next()
            .map(|s| s.trim_start_matches('['))
            .unwrap_or("")
    } else {
        trimmed.split(':').next().unwrap_or("")
    };
    matches!(host_only, "127.0.0.1" | "localhost" | "::1")
}

fn is_local_origin_header(origin: &str) -> bool {
    let trimmed = origin.trim();
    if let Some(rest) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    {
        let authority = rest.split('/').next().unwrap_or("");
        is_local_host_value(authority)
    } else {
        false
    }
}

/// Rejects DNS-rebinding `Host` headers and cross-site mutating requests (`Origin` /
/// `Sec-Fetch-Site`) so a third-party browser tab cannot mutate the local server.
async fn local_origin_guard(req: Request, next: Next) -> Result<Response, (StatusCode, String)> {
    if let Some(host) = req.headers().get(header::HOST).and_then(|v| v.to_str().ok()) {
        if !is_local_host_value(host) {
            return Err((
                StatusCode::FORBIDDEN,
                "Blocked request with non-local Host header.".into(),
            ));
        }
    }

    let is_mutation = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::DELETE | Method::PATCH
    );
    if is_mutation {
        if let Some(sec_fetch) = req
            .headers()
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
        {
            if sec_fetch.trim().eq_ignore_ascii_case("cross-site") {
                return Err((
                    StatusCode::FORBIDDEN,
                    "Blocked cross-site state-changing request.".into(),
                ));
            }
        }
        if let Some(origin) = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
            if !is_local_origin_header(origin) {
                return Err((
                    StatusCode::FORBIDDEN,
                    "Blocked mutating request from non-local Origin.".into(),
                ));
            }
        }
    }

    Ok(next.run(req).await)
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(health_check))
        .route("/api/auth/status", get(auth_status_handler))
        .route("/api/auth/setup", post(auth_setup_handler))
        .route("/api/auth/login", post(auth_login_handler))
        .route("/api/auth/logout", post(auth_logout_handler))
        .route("/api/auth/me", get(auth_me_handler))
        .route("/api/users", get(list_users_handler).post(create_user_handler))
        .route(
            "/api/users/{id}",
            axum::routing::put(update_user_handler).delete(delete_user_handler),
        )
        .route(
            "/api/users/{id}/password",
            post(change_user_password_handler),
        )
        .route("/api/dashboard", get(get_dashboard_stats))
        .route("/api/dashboard/insights", get(get_dashboard_insights_handler))
        .route("/api/search", get(global_search_handler))
        .route(
            "/api/financial-years",
            get(list_financial_years)
                .post(create_financial_year)
                .put(update_financial_year)
                .delete(delete_financial_year),
        )
        .route(
            "/api/hoas",
            get(list_hoas).post(upsert_hoa).delete(delete_hoa),
        )
        .route("/api/utils/sanitize-hoa", post(sanitize_hoa_input))
        .route("/api/utils/amount-to-words", post(amount_to_words))
        .route("/api/allotments/preview", post(preview_allotment_upload))
        .route("/api/allotments/commit", post(commit_parsed_allotments))
        .route("/api/allotments/manual", post(add_manual_allotment))
        .route(
            "/api/allotments/pdf",
            post(upload_allotment_pdf)
                .get(download_allotment_pdf)
                .delete(delete_allotment_pdf),
        )
        .route("/api/allotments", get(list_allotments).put(update_allotment))
        .route(
            "/api/bills",
            get(list_bills)
                .post(create_bill)
                .put(update_bill)
                .delete(delete_bill),
        )
        .route("/api/bills/detail", get(get_bill_detail))
        .route("/api/bills/reassign-type", post(reassign_bill_types))
        .route(
            "/api/bills/assign-allotment",
            post(assign_allotment_to_bills),
        )
        .route("/api/bills/bulk-status", post(bulk_update_bill_statuses))
        .route(
            "/api/bills/import-vbgramg-excel",
            post(upload_vbgramg_fto_excel),
        )
        .route("/api/bills/eb02/preview", post(preview_eb02_upload))
        .route("/api/bills/eb02/commit", post(commit_eb02_upload))
        .route("/api/bills/eb02/reconcile", post(reconcile_eb02_upload))
        .route("/api/bills/{id}/treasury", axum::routing::put(update_bill_treasury_handler))
        .route("/api/bills/rejected", get(list_rejected_bills_handler))
        .route("/api/bills/{id}/reject", post(reject_bill_handler))
        .route("/api/bills/{id}/restore", post(restore_rejected_bill_handler))
        .route("/api/bills/check-duplicates", post(check_bill_duplicates_handler))
        .route("/api/reports/sd-ledger", get(sd_ledger_report_handler))
        .route("/api/sd-releases", post(create_sd_release_handler))
        .route("/api/sd-releases/{id}", delete(delete_sd_release_handler))
        .route("/api/vendors/payment-summary", get(vendor_payment_summary_handler))
        .route("/api/vendors/ledger", get(vendor_ledger_handler))
        .route("/api/allotments/audit-history", get(allotment_audit_history_handler))
        .route(
            "/api/attention-resolutions",
            get(list_attention_resolutions_handler)
                .post(upsert_attention_resolution_handler)
                .delete(delete_attention_resolution_handler),
        )
        .route(
            "/api/allotments/pdf/auto-match/preview",
            post(auto_match_allotment_pdfs_preview)
                .layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route(
            "/api/allotments/pdf/auto-match/commit",
            post(auto_match_allotment_pdfs_commit)
                .layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route("/api/export/audit-pack", get(export_audit_pack_handler))
        .route("/api/bills/file-movement-zip", post(export_file_movement_zip_handler))
        .route("/api/challans", get(list_challans_handler).post(create_challan_handler))
        .route("/api/challans/{id}", delete(delete_challan_handler))
        .route("/api/reports/challan-quarterly", get(challan_quarterly_report_handler))
        .route("/api/vendors", get(list_vendors_handler).post(upsert_vendor_handler))
        .route(
            "/api/vendors/{id}",
            axum::routing::put(update_vendor_handler).delete(delete_vendor_handler),
        )
        .route("/api/profiles", get(list_profiles_handler).post(create_profile_handler))
        .route("/api/profiles/switch", post(switch_profile_handler))
        .route("/api/database/backup-encrypted", post(backup_encrypted_handler))
        .route(
            "/api/database/restore-encrypted",
            post(restore_encrypted_handler).layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route("/api/reports/surrender-planning", get(surrender_planning_handler))
        .route("/api/financial-years/rollover", post(fy_rollover_handler))
        .route("/api/undo", get(list_undo_handler))
        .route("/api/undo/{id}", post(execute_undo_handler))
        .route(
            "/api/downloads/save-file",
            post(save_download_to_configured_dir_handler)
                .layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route("/api/settings/open-download-dir", post(open_download_dir_handler))
        .route("/api/system/check-update", get(check_update_handler))
        .route("/api/gdrive/status", get(gdrive_status_handler))
        .route("/api/gdrive/config", axum::routing::put(gdrive_save_config_handler))
        .route("/api/gdrive/auth/start", post(gdrive_auth_start_handler))
        .route("/api/gdrive/oauth/callback", get(gdrive_oauth_callback_handler))
        .route("/api/gdrive/auth/complete", post(gdrive_auth_complete_handler))
        .route("/api/gdrive/disconnect", post(gdrive_disconnect_handler))
        .route("/api/gdrive/sync/check-on-open", post(gdrive_check_on_open_handler))
        .route("/api/gdrive/backup", post(gdrive_backup_handler))
        .route("/api/gdrive/restore", post(gdrive_restore_handler))
        .route("/api/gdrive/snapshots", get(gdrive_snapshots_handler))
        .route("/api/export/vbgramg-bills", post(export_vbgramg_bills_excel))
        .route("/api/bills/{bill_id}/history", get(list_bill_audit_history))
        .route(
            "/api/bills/{bill_id}/history/{event_id}/undo",
            post(undo_bill_audit_history),
        )
        .route("/api/bills/batch-excel", post(upload_standard_batch_excel))
        .route("/api/bills/parse-emd-excel", post(upload_emd_excel_rows))
        .route("/api/bills/parse-pba-excel", post(upload_pba_excel_rows))
        .route(
            "/api/templates/excel/standard-batch",
            get(download_sample_standard_excel),
        )
        .route(
            "/api/templates/excel/emd-rows",
            get(download_sample_emd_excel),
        )
        .route(
            "/api/templates/excel/pba-rows",
            get(download_sample_pba_excel),
        )
        .route(
            "/api/bills/sanction-pdf",
            post(generate_sanction_pdf).get(download_sanction_pdf),
        )
        .route(
            "/api/bills/sanction-pdf/batch",
            post(download_batch_sanction_pdf),
        )
        .route("/api/export/closing-balance", get(export_closing_balance))
        .route("/api/export/bill-register", get(export_bill_register))
        .route(
            "/api/reports/emd-beneficiaries",
            get(get_emd_beneficiaries_report),
        )
        .route(
            "/api/reports/pba-beneficiaries",
            get(get_pba_beneficiaries_report),
        )
        .route(
            "/api/reports/bill-deductions",
            get(get_bill_deductions_report),
        )
        .route("/api/reports/wbjit-mgnrega", get(get_wbjit_mgnrega_report))
        .route(
            "/api/reports/vbgramg-gp-allotment",
            get(get_vbgramg_gp_allotment_report),
        )
        .route(
            "/api/reports/vbgramg-gp-status",
            get(get_vbgramg_gp_status_report),
        )
        .route("/api/export/report-pdf", post(export_dynamic_report_pdf))
        .route("/api/export/report-excel", post(export_dynamic_report_excel))
        .route("/api/export/multi-section-pdf", post(export_multi_section_pdf_handler))
        .route("/api/export/multi-sheet-excel", post(export_multi_sheet_excel_handler))
        .route(
            "/api/export/emd-beneficiaries",
            get(export_emd_beneficiaries_excel),
        )
        .route(
            "/api/export/pba-beneficiaries",
            get(export_pba_beneficiaries_excel),
        )
        .route(
            "/api/export/bill-deductions",
            get(export_bill_deductions_excel),
        )
        .route("/api/export/wbjit-mgnrega", get(export_wbjit_mgnrega_excel))
        .route(
            "/api/export/filtered/closing-balance",
            post(export_filtered_closing_balance),
        )
        .route(
            "/api/export/filtered/bill-register",
            post(export_filtered_bill_register),
        )
        .route(
            "/api/export/filtered/emd-beneficiaries",
            post(export_filtered_emd_beneficiaries_excel),
        )
        .route(
            "/api/export/filtered/pba-beneficiaries",
            post(export_filtered_pba_beneficiaries_excel),
        )
        .route(
            "/api/export/filtered/bill-deductions",
            post(export_filtered_bill_deductions_excel),
        )
        .route(
            "/api/export/filtered/wbjit-mgnrega",
            post(export_filtered_wbjit_mgnrega_excel),
        )
        .route("/api/settings", get(get_settings).put(save_settings))
        .route("/api/settings/typst-status", get(get_typst_status))
        .route("/api/bill-types", get(list_bill_types).post(save_bill_type))
        .route(
            "/api/bill-types/{code}/preview",
            get(preview_bill_type_template),
        )
        .route(
            "/api/bill-types/{code}/deactivate",
            post(deactivate_bill_type),
        )
        .route("/api/bill-types/{code}", delete(delete_bill_type))
        .route("/api/settings/emblem", get(get_emblem).post(upload_emblem))
        .route("/api/database/path", get(get_database_path))
        .route("/api/database/status", get(get_database_status))
        .route("/api/database/backup", get(backup_database))
        .route("/api/database/backup-bundle", get(backup_database_bundle))
        .route("/api/database/backup-now", post(run_backup_now))
        .route(
            "/api/database/restore",
            post(restore_database).layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .route("/api/database/delete-all", post(delete_all_data))
        .route("/api/database/import-access", post(import_access_database))
        .route(
            "/api/database/import-access-file",
            post(import_access_file_handler).layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
        )
        .layer(DefaultBodyLimit::max(32 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_rbac_middleware,
        ))
        .layer(middleware::from_fn(local_origin_guard))
        .with_state(state)
        .fallback(serve_frontend)
}


fn attachment_response(
    bytes: Vec<u8>,
    content_type: &str,
    filename: &str,
) -> Result<Response, (StatusCode, String)> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", filename),
        )
        .body(Body::from(bytes))
        .map_err(|e| internal_err(e.to_string()))
}

async fn serve_frontend(uri: Uri) -> impl IntoResponse {
    let path = uri.path().trim_start_matches('/');
    let requested = if path.is_empty() { "index.html" } else { path };

    if let Some(asset) = FrontendAssets::get(requested) {
        let mime = mime_guess::from_path(requested).first_or_octet_stream();
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime.as_ref())
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::X_FRAME_OPTIONS, "SAMEORIGIN")
            .header(header::REFERRER_POLICY, "same-origin")
            .body(Body::from(asset.data.into_owned()))
            .unwrap();
    }

    if let Some(index) = FrontendAssets::get("index.html") {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::X_FRAME_OPTIONS, "SAMEORIGIN")
            .header(header::REFERRER_POLICY, "same-origin")
            .body(Body::from(index.data.into_owned()))
            .unwrap();
    }

    Response::builder()
        .status(StatusCode::SERVICE_UNAVAILABLE)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::X_FRAME_OPTIONS, "SAMEORIGIN")
        .header(header::REFERRER_POLICY, "same-origin")
        .body(Body::from(
            "<h2>WBIFMS Frontend Not Built</h2><p>Run <code>npm run build</code> in the project root before building the Rust server binary, or use <code>npm run dev</code> on port 1420 for frontend development.</p>",
        ))
        .unwrap()
}


mod allotments;
mod auth_api;
mod bills;
mod reports;
mod system;

use allotments::*;
use auth_api::*;
use bills::*;
use reports::*;
use system::*;

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

#[derive(Deserialize)]
struct FyQuery {
    fy: Option<String>,
}

#[derive(Deserialize)]
struct TextInput {
    value: String,
}

#[derive(Serialize)]
struct TextOutput {
    result: String,
}

#[derive(Deserialize)]
struct AmountInput {
    amount: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tower::ServiceExt;

    fn test_router() -> (Router, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_api_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("api_test.db");
        let conn = db::open_and_init_db(&db_path).unwrap();
        let read_conn = crate::open_read_only_conn(&db_path).ok();
        let state = Arc::new(AppState {
            db: Mutex::new(conn),
            read_db: Mutex::new(read_conn),
            db_path: Mutex::new(db_path.clone()),
            base_data_dir: dir.clone(),
            default_db_path: db_path,
        });
        (build_router(state), dir)
    }

    #[tokio::test]
    async fn health_endpoint_returns_ok() {
        let (app, dir) = test_router();
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header(header::HOST, "127.0.0.1:18475")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn origin_guard_blocks_cross_origin_mutations_and_untrusted_hosts() {
        let (app, dir) = test_router();

        // Untrusted Host header blocked even on GET
        let bad_host = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header(header::HOST, "evil.example:18475")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_host.status(), StatusCode::FORBIDDEN);

        // Cross-origin POST blocked
        let bad_origin = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/financial-years")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::ORIGIN, "https://attacker.invalid")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"financial_year":"2028-2029"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_origin.status(), StatusCode::FORBIDDEN);

        // Cross-site Sec-Fetch-Site blocked on POST
        let bad_sec_fetch = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/financial-years")
                    .header(header::HOST, "localhost:18475")
                    .header("sec-fetch-site", "cross-site")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"financial_year":"2028-2029"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_sec_fetch.status(), StatusCode::FORBIDDEN);

        // Valid localhost origin POST succeeds
        let ok_post = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/financial-years")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::ORIGIN, "http://localhost:1420")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"financial_year":"2028-2029"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_post.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn typst_status_and_financial_year_endpoints_work() {
        let (app, dir) = test_router();
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/settings/typst-status")
                    .header(header::HOST, "127.0.0.1:18475")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let fy_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/financial-years")
                    .header(header::HOST, "127.0.0.1:18475")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(fy_resp.status(), StatusCode::OK);

        // Create, rename, and delete empty FY via HTTP
        let create_fy = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/financial-years")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"financial_year":"2033-2034"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_fy.status(), StatusCode::OK);

        let rename_fy = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/api/financial-years")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"old_financial_year":"2033-2034","new_financial_year":"2034-2035"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rename_fy.status(), StatusCode::OK);

        let del_fy = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::DELETE)
                    .uri("/api/financial-years?fy=2034-2035")
                    .header(header::HOST, "127.0.0.1:18475")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_fy.status(), StatusCode::NO_CONTENT);

        // Create VB-G RAM-G bill, bulk-update statuses, and export VB-G RAM-G Excel
        let create_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/bills")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{
                            "bill_no": "0100999888",
                            "bill_date": "24/12/2026",
                            "bill_type": "MGNREGA",
                            "sanction_order_no": "7100",
                            "sanction_date": "24/12/2026",
                            "hoa_accounting": "40-2505-02-101-011-00-31-02-V",
                            "financial_year": "2026-2027",
                            "purpose_text": "VB-G RAM-G Wage Bill Payment",
                            "gp_name": "ASANNAGAR",
                            "vbgramg_bill_type": "Wage Bill",
                            "it_deduction": 0,
                            "cess_deduction": 0,
                            "cgst_deduction": 0,
                            "sgst_deduction": 0,
                            "sd_deduction": 0,
                            "beneficiaries": [{"beneficiary_name": "VB-G RAM-G Wage Bill Payment of ASANNAGAR Gram Panchayat", "amount": 2500, "grn_number": "", "challan_no": "", "challan_date": ""}],
                            "ftos": [{"fto_no": "202612240001", "fto_amount": 2500}],
                            "allotment_charges": [],
                            "allow_overdraft": false
                        }"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::OK);
        let created_bytes = axum::body::to_bytes(create_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: BillDetail = serde_json::from_slice(&created_bytes).unwrap();
        assert_eq!(created.bill_status, "Prepared");
        assert_eq!(created.file_prep_status, "Pending");

        let bulk_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/bills/bulk-status")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(
                        r#"{{"bill_ids":[{}],"bill_status":"Submitted","file_prep_status":"Send Today"}}"#,
                        created.bill_id
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bulk_resp.status(), StatusCode::OK);

        let export_resp = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/export/vbgramg-bills")
                    .header(header::HOST, "127.0.0.1:18475")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(r#"{{"bill_ids":[{}]}}"#, created.bill_id)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(export_resp.status(), StatusCode::OK);
        let xlsx_bytes = axum::body::to_bytes(export_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(xlsx_bytes.starts_with(b"PK"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
