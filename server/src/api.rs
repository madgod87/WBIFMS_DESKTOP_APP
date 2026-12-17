use crate::access_import::{import_access_csvs, import_access_file};
use crate::bill_excel::{
    import_standard_batch_excel, parse_emd_excel_rows, parse_pba_excel_rows,
    sample_batch_excel_for_bill_type, sample_emd_rows_excel, sample_pba_rows_excel,
};
use crate::db;
use crate::excel_export::{
    export_bill_deductions_bytes, export_bill_register_bytes, export_closing_balance_bytes,
    export_emd_beneficiaries_bytes, export_pba_beneficiaries_bytes, export_wbjit_mgnrega_bytes,
};
use crate::models::{
    AccessImportSummary, AllotmentImportSummary, AllotmentRecord, AppSettings,
    BatchBillImportSummary, BeneficiaryInput, BillAuditEvent, BillDeductionsReportRow, BillDetail,
    BillSummary, BillTypeConfig, CreateBillRequest, DashboardStats, DatabaseRestoreSummary,
    DatabaseStatus, DeactivateBillTypeRequest, DeleteAllDataResult, EmdBeneficiaryReportRow,
    HoaMaster, ManualAllotmentInput, ParsedAllotmentRow, PbaBeneficiaryReportRow, PdfParsePreview,
    SanctionPdfResult, UpdateAllotmentRequest, UpdateBillRequest, WbjitMgnregaReport,
};
use crate::pdf_parser::{parse_allotment_csv, parse_wbifms_pdf, sanitize_hoa};
use crate::rupees_to_words::rupees_to_words;
use crate::sanction_pdf::{
    generate_batch_sanction_pdf_bytes_with_templates, generate_bill_type_template_preview,
    generate_sanction_order_pdf_bytes_with_templates, resolve_emblem_bytes, sanitize_windows_name,
    validate_bill_type_template,
};
use crate::AppState;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, State};
use axum::http::{header, StatusCode, Uri};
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

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(health_check))
        .route("/api/dashboard", get(get_dashboard_stats))
        .route(
            "/api/financial-years",
            get(list_financial_years).post(create_financial_year),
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
        .route("/api/settings", get(get_settings).put(save_settings))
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
        .route("/api/database/backup-now", post(run_backup_now))
        .route("/api/database/restore", post(restore_database))
        .route("/api/database/delete-all", post(delete_all_data))
        .route("/api/database/import-access", post(import_access_database))
        .route(
            "/api/database/import-access-file",
            post(import_access_file_handler),
        )
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(state)
        .fallback(serve_frontend)
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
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
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::get_dashboard_stats(&conn, &fy)
        .map(Json)
        .map_err(db_err)
}

async fn list_financial_years(State(state): State<Arc<AppState>>) -> ApiResult<Vec<String>> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_financial_years(&conn).map(Json).map_err(db_err)
}

#[derive(Deserialize)]
struct CreateFinancialYearPayload {
    financial_year: String,
}

async fn create_financial_year(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateFinancialYearPayload>,
) -> ApiResult<String> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::create_financial_year(&conn, &payload.financial_year)
        .map(Json)
        .map_err(db_err)
}

async fn list_hoas(State(state): State<Arc<AppState>>) -> ApiResult<Vec<HoaMaster>> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_hoas(&conn).map(Json).map_err(db_err)
}

async fn upsert_hoa(
    State(state): State<Arc<AppState>>,
    Json(hoa): Json<HoaMaster>,
) -> ApiResult<HoaMaster> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::upsert_hoa(&conn, &hoa).map(Json).map_err(db_err)
}

#[derive(Deserialize)]
struct HoaQuery {
    hoa: String,
}

async fn delete_hoa(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HoaQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::delete_hoa(&conn, &q.hoa).map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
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
        crate::bill_excel::parse_wbjit_allotment_excel(&bytes, &file_name, override_fy.as_deref())
    } else if ext == "csv" {
        parse_allotment_csv(&temp_path, override_fy.as_deref())
    } else {
        parse_wbifms_pdf(&temp_path, override_fy.as_deref())
    };
    let _ = std::fs::remove_file(&temp_path);

    parse_res.map(Json).map_err(db_err)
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
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    if payload.insert_only {
        db::insert_new_allotments_only(&mut conn, &payload.records, payload.warnings)
            .map(Json)
            .map_err(db_err)
    } else {
        db::upsert_parsed_allotments(&mut conn, &payload.records, payload.warnings)
            .map(Json)
            .map_err(db_err)
    }
}

async fn add_manual_allotment(
    State(state): State<Arc<AppState>>,
    Json(input): Json<ManualAllotmentInput>,
) -> ApiResult<AllotmentRecord> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::add_manual_allotment(&mut conn, &input)
        .map(Json)
        .map_err(db_err)
}

async fn update_allotment(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateAllotmentRequest>,
) -> ApiResult<AllotmentRecord> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::update_allotment(&mut conn, &req)
        .map(Json)
        .map_err(db_err)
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
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_allotments(&conn, q.fy.as_deref(), q.hoa.as_deref())
        .map(Json)
        .map_err(db_err)
}

async fn create_bill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateBillRequest>,
) -> ApiResult<BillDetail> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::create_bill(&mut conn, &req).map(Json).map_err(db_err)
}

async fn update_bill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateBillRequest>,
) -> ApiResult<BillDetail> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::update_bill(&mut conn, &req).map(Json).map_err(db_err)
}

async fn list_bills(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<BillSummary>> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_bills(&conn, q.fy.as_deref())
        .map(Json)
        .map_err(db_err)
}

#[derive(Deserialize)]
struct BillQuery {
    bill_id: i64,
}

async fn get_bill_detail(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<BillDetail> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::get_bill_detail(&conn, q.bill_id)
        .map(Json)
        .map_err(db_err)
}

async fn delete_bill(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::delete_bill(&mut conn, q.bill_id).map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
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
    let mut conn = state
        .db
        .lock()
        .map_err(|error| internal_err(error.to_string()))?;
    db::reassign_selected_bill_types(
        &mut conn,
        &payload.bill_ids,
        &payload.expected_source_code,
        &payload.target_code,
    )
    .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
    .map_err(db_err)
}

async fn list_bill_audit_history(
    State(state): State<Arc<AppState>>,
    Path(bill_id): Path<i64>,
) -> ApiResult<Vec<BillAuditEvent>> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_bill_audit_history(&conn, bill_id)
        .map(Json)
        .map_err(db_err)
}

async fn undo_bill_audit_history(
    State(state): State<Arc<AppState>>,
    Path((bill_id, event_id)): Path<(i64, i64)>,
) -> ApiResult<BillDetail> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::undo_bill_audit_history(&mut conn, bill_id, event_id)
        .map(Json)
        .map_err(db_err)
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
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    import_standard_batch_excel(
        &mut conn,
        &fields.bytes,
        &fields.file_name,
        fields.default_fy.as_deref(),
        fields.bill_type.as_deref(),
    )
    .map(Json)
    .map_err(db_err)
}

async fn upload_emd_excel_rows(multipart: Multipart) -> ApiResult<Vec<BeneficiaryInput>> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    parse_emd_excel_rows(&fields.bytes, &fields.file_name)
        .map(Json)
        .map_err(db_err)
}

async fn upload_pba_excel_rows(multipart: Multipart) -> ApiResult<Vec<BeneficiaryInput>> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    parse_pba_excel_rows(&fields.bytes, &fields.file_name)
        .map(Json)
        .map_err(db_err)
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
        .unwrap_or("STANDARD");
    let (code, display_name) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let found = db::list_bill_types(&conn, true)
            .map_err(db_err)?
            .into_iter()
            .find(|bt| bt.code.eq_ignore_ascii_case(requested));
        match found {
            Some(bt) => (bt.code, bt.display_name),
            None => (requested.to_ascii_uppercase(), requested.to_string()),
        }
    };
    let bytes = sample_batch_excel_for_bill_type(&code, &display_name).map_err(internal_err)?;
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
    let bytes = sample_emd_rows_excel().map_err(internal_err)?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Sample_EMD_Agencies.xlsx",
    )
}

async fn download_sample_pba_excel() -> Result<Response, (StatusCode, String)> {
    let bytes = sample_pba_rows_excel().map_err(internal_err)?;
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
    let (bill, settings, templates) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let bill = db::get_bill_detail(&conn, q.bill_id).map_err(db_err)?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let templates = bill_template_sources(&conn)?;
        (bill, settings, templates)
    };
    let (_, res) = generate_sanction_order_pdf_bytes_with_templates(
        &bill,
        &settings,
        &state.db_path,
        &templates,
    )
    .map_err(db_err)?;
    Ok(Json(res))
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
    let (bill, settings, templates) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let bill = db::get_bill_detail(&conn, q.bill_id).map_err(db_err)?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let templates = bill_template_sources(&conn)?;
        (bill, settings, templates)
    };
    let (pdf_bytes, res) = generate_sanction_order_pdf_bytes_with_templates(
        &bill,
        &settings,
        &state.db_path,
        &templates,
    )
    .map_err(db_err)?;
    let bytes = pdf_bytes.ok_or((StatusCode::NOT_FOUND, res.message))?;
    let filename = format!(
        "Sanction_Order_{}.pdf",
        sanitize_windows_name(&bill.bill_no)
    );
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
    let (bills, settings, templates) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let templates = bill_template_sources(&conn)?;
        let mut bills = Vec::with_capacity(payload.bill_ids.len());
        for bill_id in &payload.bill_ids {
            bills.push(db::get_bill_detail(&conn, *bill_id).map_err(db_err)?);
        }
        (bills, settings, templates)
    };

    let (pdf_bytes, res) = generate_batch_sanction_pdf_bytes_with_templates(
        &bills,
        &settings,
        &state.db_path,
        &templates,
    )
    .map_err(db_err)?;
    let bytes = pdf_bytes.ok_or((StatusCode::NOT_FOUND, res.message))?;
    let filename = format!("Sanction_Orders_Batch_{}_Bills.pdf", bills.len());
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

async fn export_closing_balance(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let (office_name, hoa_balances, allotments) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let stats = db::get_dashboard_stats(&conn, &fy).map_err(db_err)?;
        let allotments = db::list_allotments(&conn, Some(&fy), None).map_err(db_err)?;
        (settings.office_name, stats.hoa_balances, allotments)
    };
    let bytes = export_closing_balance_bytes(&office_name, &fy, &hoa_balances, &allotments)
        .map_err(internal_err)?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Closing_Balance_{}.xlsx", safe_fy),
    )
}

async fn export_bill_register(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let (office_name, bills) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let bills = db::list_bills(&conn, Some(&fy)).map_err(db_err)?;
        (settings.office_name, bills)
    };
    let bytes = export_bill_register_bytes(&office_name, &fy, &bills).map_err(internal_err)?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Register_{}.xlsx", safe_fy),
    )
}

async fn get_emd_beneficiaries_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<EmdBeneficiaryReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::report_emd_beneficiaries(&conn, &fy)
        .map(Json)
        .map_err(db_err)
}

async fn get_pba_beneficiaries_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<PbaBeneficiaryReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::report_pba_beneficiaries(&conn, &fy)
        .map(Json)
        .map_err(db_err)
}

async fn get_bill_deductions_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<BillDeductionsReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::report_bill_deductions(&conn, &fy)
        .map(Json)
        .map_err(db_err)
}

async fn get_wbjit_mgnrega_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<WbjitMgnregaReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::report_wbjit_mgnrega(&conn, &fy)
        .map(Json)
        .map_err(db_err)
}

async fn export_emd_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let (office_name, rows) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let rows = db::report_emd_beneficiaries(&conn, &fy).map_err(db_err)?;
        (settings.office_name, rows)
    };
    let bytes = export_emd_beneficiaries_bytes(&office_name, &fy, &rows).map_err(internal_err)?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("EMD_Beneficiaries_Report_{}.xlsx", safe_fy),
    )
}

async fn export_pba_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let (office_name, rows) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let rows = db::report_pba_beneficiaries(&conn, &fy).map_err(db_err)?;
        (settings.office_name, rows)
    };
    let bytes = export_pba_beneficiaries_bytes(&office_name, &fy, &rows).map_err(internal_err)?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("PBA_Beneficiaries_Report_{}.xlsx", safe_fy),
    )
}

async fn export_bill_deductions_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let (office_name, rows) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let rows = db::report_bill_deductions(&conn, &fy).map_err(db_err)?;
        (settings.office_name, rows)
    };
    let bytes = export_bill_deductions_bytes(&office_name, &fy, &rows).map_err(internal_err)?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Deductions_Report_{}.xlsx", safe_fy),
    )
}

async fn export_wbjit_mgnrega_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let (office_name, report) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        let report = db::report_wbjit_mgnrega(&conn, &fy).map_err(db_err)?;
        (settings.office_name, report)
    };
    let bytes = export_wbjit_mgnrega_bytes(&office_name, &report).map_err(internal_err)?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("WBJIT_MGNREGA_Report_{}.xlsx", safe_fy),
    )
}

async fn get_settings(State(state): State<Arc<AppState>>) -> ApiResult<AppSettings> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::get_settings(&conn).map(Json).map_err(db_err)
}

async fn save_settings(
    State(state): State<Arc<AppState>>,
    Json(settings): Json<AppSettings>,
) -> Result<StatusCode, (StatusCode, String)> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::save_settings(&mut conn, &settings).map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_bill_types(State(state): State<Arc<AppState>>) -> ApiResult<Vec<BillTypeConfig>> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_bill_types(&conn, true).map(Json).map_err(db_err)
}

async fn save_bill_type(
    State(state): State<Arc<AppState>>,
    Json(bill_type): Json<BillTypeConfig>,
) -> ApiResult<BillTypeSaveResponse> {
    let settings = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        db::get_settings(&conn).map_err(db_err)?
    };
    let validation_message = if bill_type.template_source.trim().is_empty() {
        "Using the built-in template; no custom source to validate.".to_string()
    } else {
        match validate_bill_type_template(
            &bill_type.code,
            &bill_type.entry_mode,
            &bill_type.template_source,
            &settings,
            &state.db_path,
        ) {
            Ok(()) => "Custom template compiled successfully.".to_string(),
            Err(error) if error.starts_with("Typst is not installed or configured") => {
                format!("Template saved but not validated: {}", error)
            }
            Err(error) => return Err(db_err(error)),
        }
    };
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::save_bill_type(&mut conn, &bill_type).map_err(db_err)?;
    let bill_types = db::list_bill_types(&conn, true).map_err(db_err)?;
    Ok(Json(BillTypeSaveResponse {
        bill_types,
        validation_message,
    }))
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
    let (bill_type, settings) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let bill_type = db::list_bill_types(&conn, true)
            .map_err(db_err)?
            .into_iter()
            .find(|bill_type| bill_type.code.eq_ignore_ascii_case(&code))
            .ok_or_else(|| db_err(format!("Bill type '{}' not found.", code)))?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        (bill_type, settings)
    };
    let bytes = generate_bill_type_template_preview(
        &bill_type.code,
        &bill_type.entry_mode,
        &bill_type.template_source,
        &settings,
        &state.db_path,
    )
    .map_err(db_err)?;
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
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::deactivate_bill_type(&mut conn, &code, &req)
        .map(Json)
        .map_err(db_err)
}

async fn delete_bill_type(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::delete_inactive_bill_type(&mut conn, &code).map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_emblem(State(state): State<Arc<AppState>>) -> Result<Response, (StatusCode, String)> {
    let settings = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        db::get_settings(&conn).map_err(db_err)?
    };
    let (ext, bytes) = resolve_emblem_bytes(&settings, &state.db_path)
        .ok_or_else(|| (StatusCode::NOT_FOUND, "No emblem configured".to_string()))?;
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
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    let settings = db::get_settings(&conn).map_err(db_err)?;
    let last_backup_date = db::get_last_backup_date(&conn);
    let today = db::today_iso_date();
    Ok(Json(DatabaseStatus {
        db_path: state.db_path.display().to_string(),
        is_backed_up_today: last_backup_date == today,
        last_backup_date,
        auto_backup_dir: settings.auto_backup_dir,
    }))
}

async fn backup_database(
    State(state): State<Arc<AppState>>,
) -> Result<Response, (StatusCode, String)> {
    let bytes = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        db::export_portable_backup_bytes(&conn).map_err(internal_err)?
    };
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    attachment_response(
        bytes,
        "application/octet-stream",
        &format!("wbifms_backup_{}.db", stamp),
    )
}

async fn run_backup_now(State(state): State<Arc<AppState>>) -> ApiResult<TextOutput> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    let path = db::run_daily_auto_backup(&conn, true)
        .map_err(db_err)?
        .ok_or_else(|| {
            db_err("Configure an Auto-Backup Folder first, or use Download Backup (.db).".into())
        })?;
    Ok(Json(TextOutput { result: path }))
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
                .map_err(|e| db_err(format!("Failed reading uploaded .db: {}", e)))?;
            file_bytes = Some(data.to_vec());
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("Please select a .db backup file.".into()))?;
    if !bytes.starts_with(b"SQLite format 3\0") {
        return Err(db_err(
            "Selected file is not a valid SQLite (.db) database.".into(),
        ));
    }

    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let temp_upload = std::env::temp_dir().join(format!("wbifms_restore_{}.db", stamp));
    std::fs::write(&temp_upload, &bytes)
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

    let new_conn = db::open_and_init_db(&state.db_path)
        .map_err(|e| internal_err(format!("Restored DB initialization failed: {}", e)))?;
    *db_guard = new_conn;

    Ok(Json(DatabaseRestoreSummary {
        hoas_count,
        allotments_count,
        bills_count,
        message: format!(
            "Database restored cleanly ({} HOAs, {} Allotments, {} Bills).",
            hoas_count, allotments_count, bills_count
        ),
    }))
}

async fn delete_all_data(State(state): State<Arc<AppState>>) -> ApiResult<DeleteAllDataResult> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::delete_all_data_with_backup(&mut conn, &state.db_path)
        .map(Json)
        .map_err(db_err)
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

    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    import_access_csvs(&mut conn, hoa_csv.as_deref(), &bills_bytes, &ben_bytes)
        .map(Json)
        .map_err(db_err)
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

    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let temp_path = std::env::temp_dir().join(format!("wbifms_import_{}.{}", stamp, ext));
    std::fs::write(&temp_path, &bytes)
        .map_err(|e| internal_err(format!("Failed staging Access file: {}", e)))?;

    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    let res = import_access_file(&mut conn, &temp_path);
    let _ = std::fs::remove_file(&temp_path);

    res.map(Json).map_err(db_err)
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
