use crate::db;
use crate::excel_export::{export_bill_register_bytes, export_closing_balance_bytes};
use crate::models::{
    AllotmentImportSummary, AllotmentRecord, AppSettings, BillDetail, BillSummary,
    CreateBillRequest, DashboardStats, HoaMaster, ManualAllotmentInput, ParsedAllotmentRow,
    PdfParsePreview, SanctionPdfResult,
};
use crate::pdf_parser::{parse_allotment_csv, parse_wbifms_pdf, sanitize_hoa};
use crate::rupees_to_words::rupees_to_words;
use crate::sanction_pdf::{
    ensure_bill_folder, expected_sanction_pdf_path, generate_sanction_order_pdf, open_folder_native,
    sanitize_windows_name,
};
use crate::AppState;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Query, State};
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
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
        .route("/api/financial-years", get(list_financial_years))
        .route(
            "/api/hoas",
            get(list_hoas).post(upsert_hoa).delete(delete_hoa),
        )
        .route("/api/utils/sanitize-hoa", post(sanitize_hoa_input))
        .route("/api/utils/amount-to-words", post(amount_to_words))
        .route("/api/allotments/preview", post(preview_allotment_upload))
        .route("/api/allotments/commit", post(commit_parsed_allotments))
        .route("/api/allotments/manual", post(add_manual_allotment))
        .route("/api/allotments", get(list_allotments))
        .route(
            "/api/bills",
            get(list_bills).post(create_bill).delete(delete_bill),
        )
        .route("/api/bills/detail", get(get_bill_detail))
        .route(
            "/api/bills/sanction-pdf",
            post(generate_sanction_pdf).get(download_sanction_pdf),
        )
        .route("/api/bills/open-folder", post(open_bill_folder))
        .route("/api/export/closing-balance", get(export_closing_balance))
        .route("/api/export/bill-register", get(export_bill_register))
        .route("/api/settings", get(get_settings).put(save_settings))
        .route("/api/database/path", get(get_database_path))
        .route("/api/database/backup", get(backup_database))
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
    db::get_dashboard_stats(&conn, &fy).map(Json).map_err(db_err)
}

async fn list_financial_years(State(state): State<Arc<AppState>>) -> ApiResult<Vec<String>> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::list_financial_years(&conn).map(Json).map_err(db_err)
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

    let parse_res = if ext == "csv" {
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
}

async fn commit_parsed_allotments(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CommitAllotmentsPayload>,
) -> ApiResult<AllotmentImportSummary> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::upsert_parsed_allotments(&mut conn, &payload.records, payload.warnings)
        .map(Json)
        .map_err(db_err)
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
    bill_no: String,
}

async fn get_bill_detail(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<BillDetail> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::get_bill_detail(&conn, &q.bill_no)
        .map(Json)
        .map_err(db_err)
}

async fn delete_bill(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    let mut conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    db::delete_bill(&mut conn, &q.bill_no).map_err(db_err)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn generate_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<SanctionPdfResult> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    let bill = db::get_bill_detail(&conn, &q.bill_no).map_err(db_err)?;
    let settings = db::get_settings(&conn).map_err(db_err)?;
    generate_sanction_order_pdf(&bill, &settings)
        .map(Json)
        .map_err(db_err)
}

async fn download_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> Result<Response, (StatusCode, String)> {
    let (bill, settings) = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        let bill = db::get_bill_detail(&conn, &q.bill_no).map_err(db_err)?;
        let settings = db::get_settings(&conn).map_err(db_err)?;
        (bill, settings)
    };
    let pdf_path =
        expected_sanction_pdf_path(&settings.output_base_dir, &bill.financial_year, &bill.bill_no);
    if !pdf_path.exists() {
        let res = generate_sanction_order_pdf(&bill, &settings).map_err(db_err)?;
        if !res.typst_used {
            return Err((StatusCode::NOT_FOUND, res.message));
        }
    }
    let bytes = std::fs::read(&pdf_path)
        .map_err(|e| internal_err(format!("Failed reading PDF '{}': {}", pdf_path.display(), e)))?;
    let filename = format!("Sanction_Order_{}.pdf", sanitize_windows_name(&bill.bill_no));
    attachment_response(bytes, "application/pdf", &filename)
}

#[derive(Serialize)]
struct FolderResponse {
    folder: String,
}

async fn open_bill_folder(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<FolderResponse> {
    let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
    let bill = db::get_bill_detail(&conn, &q.bill_no).map_err(db_err)?;
    let settings = db::get_settings(&conn).map_err(db_err)?;
    let folder = ensure_bill_folder(
        &settings.output_base_dir,
        &bill.financial_year,
        &bill.bill_no,
    )
    .map_err(db_err)?;
    let folder_str = folder.display().to_string();
    open_folder_native(&folder_str).map_err(db_err)?;
    Ok(Json(FolderResponse { folder: folder_str }))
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

async fn get_database_path(State(state): State<Arc<AppState>>) -> Json<TextOutput> {
    Json(TextOutput {
        result: state.db_path.display().to_string(),
    })
}

async fn backup_database(
    State(state): State<Arc<AppState>>,
) -> Result<Response, (StatusCode, String)> {
    let bytes = {
        let conn = state.db.lock().map_err(|e| internal_err(e.to_string()))?;
        conn.execute_batch("PRAGMA wal_checkpoint(FULL);")
            .map_err(|e| internal_err(format!("WAL checkpoint failed: {}", e)))?;
        std::fs::read(&state.db_path)
            .map_err(|e| internal_err(format!("Failed reading database file: {}", e)))?
    };
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M");
    attachment_response(
        bytes,
        "application/octet-stream",
        &format!("wbifms_backup_{}.db", stamp),
    )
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
