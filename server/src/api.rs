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
    export_pba_beneficiaries_bytes, export_vbgramg_bills_excel_bytes, export_wbjit_mgnrega_bytes,
};
use crate::models::{
    AccessImportSummary, AllotmentImportSummary, AllotmentRecord, AppSettings,
    AssignAllotmentRequest, BatchBillImportSummary, BillAuditEvent, BillDeductionsReportRow,
    BillDetail, BillSummary, BillTypeConfig, BulkUpdateBillStatusRequest, CreateBillRequest,
    DashboardStats, DatabaseRestoreSummary, DatabaseStatus, DeactivateBillTypeRequest,
    DeleteAllDataResult, Eb02CommitRequest, Eb02CommitSummary, Eb02PreviewResponse,
    EmdBeneficiaryReportRow, ExcelRowsParseResult, HoaClosingBalance,
    HoaMaster, ManualAllotmentInput, ParsedAllotmentRow, PbaBeneficiaryReportRow,
    PdfParsePreview, ReportExcelRequest, ReportPdfRequest, SanctionPdfResult, TypstStatus,
    UpdateAllotmentRequest, UpdateBillRequest, VbgramgFtoSyncSummary,
    VbgramgGpAllotmentExpReport, VbgramgGpStatusReport, WbjitMgnregaReport,
};
use crate::pdf_parser::{parse_allotment_csv, parse_wbifms_pdf, sanitize_hoa};
use crate::report_pdf::generate_report_pdf_bytes;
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
        f(&mut conn, &state.db_path)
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
        .route("/api/dashboard", get(get_dashboard_stats))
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
        .route("/api/database/restore", post(restore_database))
        .route("/api/database/delete-all", post(delete_all_data))
        .route("/api/database/import-access", post(import_access_database))
        .route(
            "/api/database/import-access-file",
            post(import_access_file_handler),
        )
        .layer(DefaultBodyLimit::max(256 * 1024 * 1024))
        .layer(middleware::from_fn(local_origin_guard))
        .with_state(state)
        .fallback(serve_frontend)
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

async fn preview_eb02_upload(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<Eb02PreviewResponse> {
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        if field.name() == Some("file") {
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| db_err(format!("Failed reading PDF bytes: {}", e)))?
                    .to_vec(),
            );
        }
    }
    let bytes = file_bytes.ok_or_else(|| db_err("Please select an EB-02 PDF file.".into()))?;
    run_db(state, move |conn, _| {
        crate::eb02_parser::preview_eb02_pdf(conn, &bytes)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn commit_eb02_upload(
    State(state): State<Arc<AppState>>,
    Json(req): Json<Eb02CommitRequest>,
) -> ApiResult<Eb02CommitSummary> {
    run_db(state, move |conn, _| {
        db::commit_eb02_bills(conn, &req).map(Json).map_err(db_err)
    })
    .await
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[derive(Deserialize)]
struct FyQuery {
    fy: Option<String>,
}

async fn get_dashboard_stats(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<DashboardStats> {
    let fy = q.fy.unwrap_or_default();
    run_db(state, move |conn, _| {
        db::get_dashboard_stats(conn, &fy).map(Json).map_err(db_err)
    })
    .await
}

async fn list_financial_years(State(state): State<Arc<AppState>>) -> ApiResult<Vec<String>> {
    run_db(state, |conn, _| {
        db::list_financial_years(conn).map(Json).map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct CreateFinancialYearPayload {
    financial_year: String,
}

#[derive(Deserialize)]
struct UpdateFinancialYearPayload {
    old_financial_year: String,
    new_financial_year: String,
}

async fn create_financial_year(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateFinancialYearPayload>,
) -> ApiResult<String> {
    run_db(state, move |conn, _| {
        db::create_financial_year(conn, &payload.financial_year)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn update_financial_year(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateFinancialYearPayload>,
) -> ApiResult<String> {
    run_db(state, move |conn, _| {
        db::update_financial_year(
            conn,
            &payload.old_financial_year,
            &payload.new_financial_year,
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

async fn delete_financial_year(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_default();
    run_db(state, move |conn, _| {
        db::delete_financial_year(conn, &fy).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn list_hoas(State(state): State<Arc<AppState>>) -> ApiResult<Vec<HoaMaster>> {
    run_db(state, |conn, _| {
        db::list_hoas(conn).map(Json).map_err(db_err)
    })
    .await
}

async fn upsert_hoa(
    State(state): State<Arc<AppState>>,
    Json(hoa): Json<HoaMaster>,
) -> ApiResult<HoaMaster> {
    run_db(state, move |conn, _| {
        db::upsert_hoa(conn, &hoa).map(Json).map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct HoaQuery {
    hoa: String,
}

async fn delete_hoa(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HoaQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        db::delete_hoa(conn, &q.hoa).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

#[derive(Deserialize)]
struct TextInput {
    value: String,
}

#[derive(Serialize)]
struct TextOutput {
    result: String,
}

async fn sanitize_hoa_input(Json(input): Json<TextInput>) -> Json<TextOutput> {
    Json(TextOutput {
        result: sanitize_hoa(&input.value),
    })
}

#[derive(Deserialize)]
struct AmountInput {
    amount: f64,
}

async fn amount_to_words(Json(input): Json<AmountInput>) -> Json<TextOutput> {
    Json(TextOutput {
        result: rupees_to_words(input.amount),
    })
}

async fn preview_allotment_upload(mut multipart: Multipart) -> ApiResult<PdfParsePreview> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("upload.pdf");
    let mut override_fy: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart upload error: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            if let Some(fname) = field.file_name() {
                file_name = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| db_err(format!("Failed reading uploaded file: {}", e)))?;
            file_bytes = Some(data.to_vec());
        } else if name == "override_fy" {
            let txt = field
                .text()
                .await
                .map_err(|e| db_err(format!("Failed reading override_fy: {}", e)))?;
            let trimmed = txt.trim().to_string();
            if !trimmed.is_empty() {
                override_fy = Some(trimmed);
            }
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("No file uploaded under field 'file'.".into()))?;
    run_blocking(move || {
        let ext = PathBuf::from(&file_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("pdf")
            .to_lowercase();

        let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
        let temp_path = std::env::temp_dir().join(format!("wbifms_upload_{}.{}", stamp, ext));
        std::fs::write(&temp_path, &bytes)
            .map_err(|e| internal_err(format!("Failed staging uploaded file: {}", e)))?;

        let parse_res = if ext == "xlsx" || ext == "xls" || ext == "xlsm" || ext == "ods" {
            crate::bill_excel::parse_wbjit_allotment_excel(
                &bytes,
                &file_name,
                override_fy.as_deref(),
            )
        } else if ext == "csv" {
            parse_allotment_csv(&temp_path, override_fy.as_deref())
        } else {
            parse_wbifms_pdf(&temp_path, override_fy.as_deref())
        };
        let _ = std::fs::remove_file(&temp_path);

        parse_res.map(Json).map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct CommitAllotmentsPayload {
    records: Vec<ParsedAllotmentRow>,
    warnings: Vec<String>,
    #[serde(default)]
    insert_only: bool,
}

async fn commit_parsed_allotments(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CommitAllotmentsPayload>,
) -> ApiResult<AllotmentImportSummary> {
    run_db(state, move |conn, _| {
        if payload.insert_only {
            db::insert_new_allotments_only(conn, &payload.records, payload.warnings)
                .map(Json)
                .map_err(db_err)
        } else {
            db::upsert_parsed_allotments(conn, &payload.records, payload.warnings)
                .map(Json)
                .map_err(db_err)
        }
    })
    .await
}

async fn add_manual_allotment(
    State(state): State<Arc<AppState>>,
    Json(input): Json<ManualAllotmentInput>,
) -> ApiResult<AllotmentRecord> {
    run_db(state, move |conn, _| {
        db::add_manual_allotment(conn, &input)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn update_allotment(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateAllotmentRequest>,
) -> ApiResult<AllotmentRecord> {
    run_db(state, move |conn, _| {
        db::update_allotment(conn, &req).map(Json).map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct ListAllotmentsQuery {
    fy: Option<String>,
    hoa: Option<String>,
}

async fn list_allotments(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListAllotmentsQuery>,
) -> ApiResult<Vec<AllotmentRecord>> {
    run_db(state, move |conn, _| {
        db::list_allotments(conn, q.fy.as_deref(), q.hoa.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct AllotmentKeyQuery {
    allotment_key: String,
    inline: Option<u8>,
}

async fn upload_allotment_pdf(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<AllotmentRecord> {
    let mut allotment_key: Option<String> = None;
    let mut filename = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        match field.name() {
            Some("allotment_key") => {
                allotment_key = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| db_err(format!("Failed reading allotment_key: {}", e)))?,
                );
            }
            Some("file") => {
                filename = field.file_name().unwrap_or("allotment.pdf").to_string();
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| db_err(format!("Failed reading PDF bytes: {}", e)))?
                        .to_vec(),
                );
            }
            _ => {}
        }
    }

    let key = allotment_key.ok_or_else(|| db_err("Missing allotment_key.".into()))?;
    let bytes = file_bytes.ok_or_else(|| db_err("Please select a PDF file.".into()))?;
    run_db(state, move |conn, db_path| {
        db::save_allotment_pdf(conn, db_path, &key, &filename, &bytes)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn download_allotment_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AllotmentKeyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let key = q.allotment_key;
    let (filename, bytes) = run_db(state, move |conn, db_path| {
        db::get_allotment_pdf_bytes(conn, db_path, &key).map_err(db_err)
    })
    .await?;
    let disposition = if q.inline.unwrap_or(0) == 1 {
        format!("inline; filename=\"{}\"", filename.replace('"', "_"))
    } else {
        format!("attachment; filename=\"{}\"", filename.replace('"', "_"))
    };
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        bytes,
    )
        .into_response())
}

async fn delete_allotment_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AllotmentKeyQuery>,
) -> ApiResult<AllotmentRecord> {
    let key = q.allotment_key;
    run_db(state, move |conn, db_path| {
        db::delete_allotment_pdf(conn, db_path, &key)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn create_bill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateBillRequest>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        db::create_bill(conn, &req).map(Json).map_err(db_err)
    })
    .await
}

async fn update_bill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateBillRequest>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        db::update_bill(conn, &req).map(Json).map_err(db_err)
    })
    .await
}

async fn list_bills(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<BillSummary>> {
    run_db(state, move |conn, _| {
        db::list_bills(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct BillQuery {
    bill_id: i64,
}

async fn get_bill_detail(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        db::get_bill_detail(conn, q.bill_id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn delete_bill(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        db::delete_bill(conn, q.bill_id).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

#[derive(Deserialize)]
struct ReassignBillTypesPayload {
    bill_ids: Vec<i64>,
    expected_source_code: String,
    target_code: String,
}

#[derive(Serialize)]
struct ReassignBillTypesResult {
    updated_count: usize,
}

async fn reassign_bill_types(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ReassignBillTypesPayload>,
) -> ApiResult<ReassignBillTypesResult> {
    run_db(state, move |conn, _| {
        db::reassign_selected_bill_types(
            conn,
            &payload.bill_ids,
            &payload.expected_source_code,
            &payload.target_code,
        )
        .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
        .map_err(db_err)
    })
    .await
}

async fn assign_allotment_to_bills(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AssignAllotmentRequest>,
) -> ApiResult<ReassignBillTypesResult> {
    run_db(state, move |conn, _| {
        db::assign_allotment_to_bills(
            conn,
            &payload.bill_ids,
            &payload.allotment_key,
            payload.allow_overdraft,
        )
        .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
        .map_err(db_err)
    })
    .await
}

async fn bulk_update_bill_statuses(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<BulkUpdateBillStatusRequest>,
) -> ApiResult<ReassignBillTypesResult> {
    run_db(state, move |conn, _| {
        db::bulk_update_bill_statuses(conn, &payload)
            .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct ExportVbgramgBillsPayload {
    bill_ids: Vec<i64>,
}

async fn export_vbgramg_bills_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ExportVbgramgBillsPayload>,
) -> Result<Response, (StatusCode, String)> {
    if payload.bill_ids.is_empty() {
        return Err(db_err("Select at least one bill to export.".into()));
    }
    let bill_ids = payload.bill_ids;
    let details = run_db(state, move |conn, _| {
        let mut out = Vec::with_capacity(bill_ids.len());
        for id in bill_ids {
            out.push(db::get_bill_detail(conn, id).map_err(db_err)?);
        }
        Ok(out)
    })
    .await?;
    let bytes = run_blocking(move || export_vbgramg_bills_excel_bytes(&details).map_err(internal_err))
        .await?;
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("VBGRAMG_Bills_{}.xlsx", stamp),
    )
}

async fn list_bill_audit_history(
    State(state): State<Arc<AppState>>,
    Path(bill_id): Path<i64>,
) -> ApiResult<Vec<BillAuditEvent>> {
    run_db(state, move |conn, _| {
        db::list_bill_audit_history(conn, bill_id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn undo_bill_audit_history(
    State(state): State<Arc<AppState>>,
    Path((bill_id, event_id)): Path<(i64, i64)>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        db::undo_bill_audit_history(conn, bill_id, event_id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

struct UploadedExcelFields {
    bytes: Vec<u8>,
    file_name: String,
    default_fy: Option<String>,
    bill_type: Option<String>,
}

async fn read_uploaded_excel_fields(
    mut multipart: Multipart,
) -> Result<UploadedExcelFields, (StatusCode, String)> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("upload.xlsx");
    let mut default_fy: Option<String> = None;
    let mut bill_type: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart upload error: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            if let Some(fname) = field.file_name() {
                file_name = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| db_err(format!("Failed reading uploaded file: {}", e)))?;
            file_bytes = Some(data.to_vec());
        } else if name == "default_fy" {
            let txt = field.text().await.unwrap_or_default();
            let trimmed = txt.trim().to_string();
            if !trimmed.is_empty() {
                default_fy = Some(trimmed);
            }
        } else if name == "bill_type" {
            let txt = field.text().await.unwrap_or_default();
            let trimmed = txt.trim().to_string();
            if !trimmed.is_empty() {
                bill_type = Some(trimmed);
            }
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("No file uploaded under field 'file'.".into()))?;
    Ok(UploadedExcelFields {
        bytes,
        file_name,
        default_fy,
        bill_type,
    })
}

async fn upload_standard_batch_excel(
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<BatchBillImportSummary> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_db(state, move |conn, _| {
        import_standard_batch_excel(
            conn,
            &fields.bytes,
            &fields.file_name,
            fields.default_fy.as_deref(),
            fields.bill_type.as_deref(),
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

async fn upload_vbgramg_fto_excel(
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<VbgramgFtoSyncSummary> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_db(state, move |conn, _| {
        sync_vbgramg_fto_excel(
            conn,
            &fields.bytes,
            &fields.file_name,
            fields.default_fy.as_deref(),
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

async fn upload_emd_excel_rows(multipart: Multipart) -> ApiResult<ExcelRowsParseResult> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_blocking(move || {
        parse_emd_excel_with_deductions(&fields.bytes, &fields.file_name)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn upload_pba_excel_rows(multipart: Multipart) -> ApiResult<ExcelRowsParseResult> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_blocking(move || {
        parse_pba_excel_with_deductions(&fields.bytes, &fields.file_name)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
struct BatchTemplateQuery {
    bill_type: Option<String>,
}

async fn download_sample_standard_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BatchTemplateQuery>,
) -> Result<Response, (StatusCode, String)> {
    let requested = q
        .bill_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("STANDARD")
        .to_string();
    let (code, bytes) = run_db(state, move |conn, _| {
        let found = db::list_bill_types(conn, true)
            .map_err(db_err)?
            .into_iter()
            .find(|bt| bt.code.eq_ignore_ascii_case(&requested));
        let (code, display_name, entry_mode) = match found {
            Some(bt) => (bt.code, bt.display_name, bt.entry_mode),
            None => (
                requested.to_ascii_uppercase(),
                requested,
                "STANDARD".to_string(),
            ),
        };
        let bytes = sample_batch_excel_for_bill_type(&code, &display_name, &entry_mode)
            .map_err(internal_err)?;
        Ok((code, bytes))
    })
    .await?;
    let filename = if code.eq_ignore_ascii_case("STANDARD") {
        "Sample_Standard_Batch_Bills.xlsx".to_string()
    } else {
        format!("Sample_{}_Batch_Bills.xlsx", sanitize_windows_name(&code))
    };
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &filename,
    )
}

async fn download_sample_emd_excel() -> Result<Response, (StatusCode, String)> {
    let bytes = run_blocking(|| sample_emd_rows_excel().map_err(internal_err)).await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Sample_EMD_Agencies.xlsx",
    )
}

async fn download_sample_pba_excel() -> Result<Response, (StatusCode, String)> {
    let bytes = run_blocking(|| sample_pba_rows_excel().map_err(internal_err)).await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Sample_PBA_Beneficiaries.xlsx",
    )
}

async fn generate_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<SanctionPdfResult> {
    let bill_id = q.bill_id;
    let db_path = state.db_path.clone();
    let (bill, settings, templates) = run_db(state, move |conn, _| {
        let bill = db::get_bill_detail(conn, bill_id).map_err(db_err)?;
        let settings = db::get_settings(conn).map_err(db_err)?;
        let templates = bill_template_sources(conn)?;
        Ok((bill, settings, templates))
    })
    .await?;
    run_blocking(move || {
        let (_, res) = generate_sanction_order_pdf_bytes_with_templates(
            &bill, &settings, &db_path, &templates,
        )
        .map_err(db_err)?;
        Ok(Json(res))
    })
    .await
}

#[derive(Deserialize)]
struct SanctionPdfQuery {
    bill_id: i64,
    inline: Option<String>,
}

async fn download_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SanctionPdfQuery>,
) -> Result<Response, (StatusCode, String)> {
    let bill_id = q.bill_id;
    let db_path = state.db_path.clone();
    let (bill, settings, templates) = run_db(state, move |conn, _| {
        let bill = db::get_bill_detail(conn, bill_id).map_err(db_err)?;
        let settings = db::get_settings(conn).map_err(db_err)?;
        let templates = bill_template_sources(conn)?;
        Ok((bill, settings, templates))
    })
    .await?;
    let (bill_no, bytes) = run_blocking(move || {
        let (pdf_bytes, res) = generate_sanction_order_pdf_bytes_with_templates(
            &bill, &settings, &db_path, &templates,
        )
        .map_err(db_err)?;
        let bytes = pdf_bytes.ok_or((StatusCode::NOT_FOUND, res.message))?;
        Ok((bill.bill_no, bytes))
    })
    .await?;
    let filename = format!("Sanction_Order_{}.pdf", sanitize_windows_name(&bill_no));
    let is_inline = matches!(q.inline.as_deref(), Some("1") | Some("true"));
    let disposition = if is_inline {
        format!("inline; filename=\"{}\"", filename)
    } else {
        format!("attachment; filename=\"{}\"", filename)
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| internal_err(e.to_string()))
}

#[derive(Deserialize)]
struct BatchSanctionPdfPayload {
    bill_ids: Vec<i64>,
    #[serde(default)]
    inline: bool,
}

async fn download_batch_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<BatchSanctionPdfPayload>,
) -> Result<Response, (StatusCode, String)> {
    if payload.bill_ids.is_empty() {
        return Err(db_err("Select at least one bill.".to_string()));
    }
    let bill_ids = payload.bill_ids;
    let db_path = state.db_path.clone();
    let (bills, settings, templates) = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let templates = bill_template_sources(conn)?;
        let mut bills = Vec::with_capacity(bill_ids.len());
        for bill_id in &bill_ids {
            bills.push(db::get_bill_detail(conn, *bill_id).map_err(db_err)?);
        }
        Ok((bills, settings, templates))
    })
    .await?;

    let count = bills.len();
    let bytes = run_blocking(move || {
        let (pdf_bytes, res) = generate_batch_sanction_pdf_bytes_with_templates(
            &bills, &settings, &db_path, &templates,
        )
        .map_err(db_err)?;
        pdf_bytes.ok_or((StatusCode::NOT_FOUND, res.message))
    })
    .await?;
    let filename = format!("Sanction_Orders_Batch_{}_Bills.pdf", count);
    let disposition = if payload.inline {
        format!("inline; filename=\"{}\"", filename)
    } else {
        format!("attachment; filename=\"{}\"", filename)
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| internal_err(e.to_string()))
}

fn bill_template_sources(
    conn: &rusqlite::Connection,
) -> Result<HashMap<String, String>, (StatusCode, String)> {
    db::list_bill_types(conn, true)
        .map(|types| {
            types
                .into_iter()
                .filter(|t| !t.template_source.trim().is_empty())
                .map(|t| (t.code, t.template_source))
                .collect()
        })
        .map_err(db_err)
}

async fn get_office_name(state: Arc<AppState>) -> Result<String, (StatusCode, String)> {
    run_db(state, |conn, _| {
        db::get_settings(conn).map(|s| s.office_name).map_err(db_err)
    })
    .await
}

async fn export_closing_balance(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let stats = db::get_dashboard_stats(conn, &fy_for_db).map_err(db_err)?;
        let allotments = db::list_allotments(conn, Some(&fy_for_db), None).map_err(db_err)?;
        export_closing_balance_bytes(
            &settings.office_name,
            &fy_for_db,
            &stats.hoa_balances,
            &allotments,
        )
        .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Closing_Balance_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
struct FilteredClosingBalancePayload {
    financial_year: String,
    hoa_balances: Vec<HoaClosingBalance>,
    allotments: Vec<AllotmentRecord>,
}

async fn export_filtered_closing_balance(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredClosingBalancePayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_closing_balance_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.hoa_balances,
            &payload.allotments,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Closing_Balance_{}_Filtered.xlsx", safe_fy),
    )
}

async fn export_bill_register(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let bills = db::list_bills(conn, Some(&fy_for_db)).map_err(db_err)?;
        export_bill_register_bytes(&settings.office_name, &fy_for_db, &bills).map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Register_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
struct FilteredBillRegisterPayload {
    financial_year: String,
    bills: Vec<BillSummary>,
}

async fn export_filtered_bill_register(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredBillRegisterPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_bill_register_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.bills,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Register_{}_Filtered.xlsx", safe_fy),
    )
}

async fn get_emd_beneficiaries_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<EmdBeneficiaryReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_emd_beneficiaries(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn get_pba_beneficiaries_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<PbaBeneficiaryReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_pba_beneficiaries(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn get_bill_deductions_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<BillDeductionsReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_bill_deductions(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn get_wbjit_mgnrega_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<WbjitMgnregaReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_wbjit_mgnrega(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn get_vbgramg_gp_allotment_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<VbgramgGpAllotmentExpReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_vbgramg_gp_allotment_exp(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn get_vbgramg_gp_status_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<VbgramgGpStatusReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_vbgramg_gp_status(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn export_dynamic_report_pdf(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ReportPdfRequest>,
) -> Result<Response, (StatusCode, String)> {
    let settings = run_db(state, |conn, _| db::get_settings(conn).map_err(db_err)).await?;
    let safe_prefix = sanitize_windows_name(&req.filename_prefix);
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    let bytes = run_blocking(move || generate_report_pdf_bytes(&req, &settings).map_err(db_err))
        .await?;
    attachment_response(
        bytes,
        "application/pdf",
        &format!("{}_{}.pdf", safe_prefix, stamp),
    )
}

async fn export_dynamic_report_excel(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ReportExcelRequest>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_prefix = sanitize_windows_name(&req.filename_prefix);
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    let bytes = run_blocking(move || {
        export_dynamic_report_excel_bytes(&office_name, &req).map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("{}_{}.xlsx", safe_prefix, stamp),
    )
}

async fn export_emd_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let rows = db::report_emd_beneficiaries(conn, &fy_for_db).map_err(db_err)?;
        export_emd_beneficiaries_bytes(&settings.office_name, &fy_for_db, &rows)
            .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("EMD_Beneficiaries_Report_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
struct FilteredEmdPayload {
    financial_year: String,
    rows: Vec<EmdBeneficiaryReportRow>,
}

async fn export_filtered_emd_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredEmdPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_emd_beneficiaries_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.rows,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("EMD_Beneficiaries_Report_{}_Filtered.xlsx", safe_fy),
    )
}

async fn export_pba_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let rows = db::report_pba_beneficiaries(conn, &fy_for_db).map_err(db_err)?;
        export_pba_beneficiaries_bytes(&settings.office_name, &fy_for_db, &rows)
            .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("PBA_Beneficiaries_Report_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
struct FilteredPbaPayload {
    financial_year: String,
    rows: Vec<PbaBeneficiaryReportRow>,
}

async fn export_filtered_pba_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredPbaPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_pba_beneficiaries_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.rows,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("PBA_Beneficiaries_Report_{}_Filtered.xlsx", safe_fy),
    )
}

async fn export_bill_deductions_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let rows = db::report_bill_deductions(conn, &fy_for_db).map_err(db_err)?;
        export_bill_deductions_bytes(&settings.office_name, &fy_for_db, &rows)
            .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Deductions_Report_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
struct FilteredDeductionsPayload {
    financial_year: String,
    rows: Vec<BillDeductionsReportRow>,
}

async fn export_filtered_bill_deductions_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredDeductionsPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_bill_deductions_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.rows,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Deductions_Report_{}_Filtered.xlsx", safe_fy),
    )
}

async fn export_wbjit_mgnrega_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let report = db::report_wbjit_mgnrega(conn, &fy_for_db).map_err(db_err)?;
        export_wbjit_mgnrega_bytes(&settings.office_name, &report).map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("WBJIT_MGNREGA_Report_{}.xlsx", safe_fy),
    )
}

async fn export_filtered_wbjit_mgnrega_excel(
    State(state): State<Arc<AppState>>,
    Json(mut report): Json<WbjitMgnregaReport>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&report.financial_year);
    report.financial_year = format!("{} (Filtered View)", report.financial_year);
    let bytes = run_blocking(move || {
        export_wbjit_mgnrega_bytes(&office_name, &report).map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("WBJIT_MGNREGA_Report_{}_Filtered.xlsx", safe_fy),
    )
}

async fn get_settings(State(state): State<Arc<AppState>>) -> ApiResult<AppSettings> {
    run_db(state, |conn, _| {
        db::get_settings(conn).map(Json).map_err(db_err)
    })
    .await
}

async fn get_typst_status(State(state): State<Arc<AppState>>) -> ApiResult<TypstStatus> {
    let typst_path = run_db(state, |conn, _| {
        db::get_settings(conn)
            .map(|s| s.typst_binary_path)
            .map_err(db_err)
    })
    .await?;
    run_blocking(move || Ok(Json(detect_typst_status(&typst_path)))).await
}

async fn save_settings(
    State(state): State<Arc<AppState>>,
    Json(settings): Json<AppSettings>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        db::save_settings(conn, &settings).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn list_bill_types(State(state): State<Arc<AppState>>) -> ApiResult<Vec<BillTypeConfig>> {
    run_db(state, |conn, _| {
        db::list_bill_types(conn, true).map(Json).map_err(db_err)
    })
    .await
}

async fn save_bill_type(
    State(state): State<Arc<AppState>>,
    Json(bill_type): Json<BillTypeConfig>,
) -> ApiResult<BillTypeSaveResponse> {
    let settings = run_db(state.clone(), |conn, _| {
        db::get_settings(conn).map_err(db_err)
    })
    .await?;
    let db_path = state.db_path.clone();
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
struct BillTypeSaveResponse {
    bill_types: Vec<BillTypeConfig>,
    validation_message: String,
}

async fn preview_bill_type_template(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    let db_path = state.db_path.clone();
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

async fn deactivate_bill_type(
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

async fn delete_bill_type(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        db::delete_inactive_bill_type(conn, &code).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn get_emblem(State(state): State<Arc<AppState>>) -> Result<Response, (StatusCode, String)> {
    let db_path = state.db_path.clone();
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

async fn upload_emblem(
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

    let db_dir = state
        .db_path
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

async fn get_database_path(State(state): State<Arc<AppState>>) -> Json<TextOutput> {
    Json(TextOutput {
        result: state.db_path.display().to_string(),
    })
}

async fn get_database_status(State(state): State<Arc<AppState>>) -> ApiResult<DatabaseStatus> {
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

async fn backup_database(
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

async fn backup_database_bundle(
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

async fn run_backup_now(State(state): State<Arc<AppState>>) -> ApiResult<TextOutput> {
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

async fn restore_database(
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

    let mut db_guard = state.db.lock().map_err(|e| internal_err(e.to_string()))?;

    // Save a safety pre-restore snapshot alongside wbifms.db
    if let Ok(pre_bytes) = db::export_portable_backup_bytes(&db_guard) {
        if let Some(parent) = state.db_path.parent() {
            let safety_name = format!(
                "wbifms_pre_restore_{}.db",
                chrono::Local::now().format("%Y-%m-%d_%H%M%S")
            );
            let _ = std::fs::write(parent.join(safety_name), pre_bytes);
        }
    }

    // Release file handle on Windows before replacing wbifms.db
    let mem_placeholder = rusqlite::Connection::open_in_memory()
        .map_err(|e| internal_err(format!("Failed preparing connection swap: {}", e)))?;
    let old_conn = std::mem::replace(&mut *db_guard, mem_placeholder);
    drop(old_conn);

    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{}", state.db_path.display(), suffix));
        if sidecar.exists() {
            let _ = std::fs::remove_file(&sidecar);
        }
    }

    if let Err(err) = std::fs::copy(&temp_upload, &state.db_path) {
        let _ = std::fs::remove_file(&temp_upload);
        if let Ok(reopened) = db::open_and_init_db(&state.db_path) {
            *db_guard = reopened;
        }
        return Err(internal_err(format!(
            "Failed replacing database file: {}",
            err
        )));
    }
    let _ = std::fs::remove_file(&temp_upload);

    let mut pdfs_restored = 0usize;
    if !bundle_pdfs.is_empty() {
        let pdf_dir = db::allotment_pdfs_dir(&state.db_path);
        std::fs::create_dir_all(&pdf_dir)
            .map_err(|e| internal_err(format!("Failed creating allotment_pdfs dir: {}", e)))?;
        for (fname, content) in bundle_pdfs {
            if std::fs::write(pdf_dir.join(&fname), content).is_ok() {
                pdfs_restored += 1;
            }
        }
    }

    let new_conn = db::open_and_init_db(&state.db_path)
        .map_err(|e| internal_err(format!("Restored DB initialization failed: {}", e)))?;
    *db_guard = new_conn;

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

async fn delete_all_data(State(state): State<Arc<AppState>>) -> ApiResult<DeleteAllDataResult> {
    run_db(state, |conn, db_path| {
        db::delete_all_data_with_backup(conn, db_path)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

async fn import_access_database(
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

async fn import_access_file_handler(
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
            .body(Body::from(asset.data.into_owned()))
            .unwrap();
    }

    if let Some(index) = FrontendAssets::get("index.html") {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Body::from(index.data.into_owned()))
            .unwrap();
    }

    Response::builder()
        .status(StatusCode::SERVICE_UNAVAILABLE)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Body::from(
            "<h2>WBIFMS Frontend Not Built</h2><p>Run <code>npm run build</code> in the project root before building the Rust server binary, or use <code>npm run dev</code> on port 1420 for frontend development.</p>",
        ))
        .unwrap()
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
        let state = Arc::new(AppState {
            db: Mutex::new(conn),
            db_path,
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
