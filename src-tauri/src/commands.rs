use crate::db;
use crate::excel_export::{export_bill_register_xlsx, export_closing_balance_xlsx};
use crate::models::{
    AllotmentImportSummary, AllotmentRecord, AppSettings, BillDetail, BillSummary,
    CreateBillRequest, DashboardStats, HoaMaster, ManualAllotmentInput, ParsedAllotmentRow,
    PdfParsePreview, SanctionPdfResult,
};
use crate::pdf_parser::{parse_allotment_csv, parse_wbifms_pdf, sanitize_hoa};
use crate::rupees_to_words::rupees_to_words;
use crate::sanction_pdf::{ensure_bill_folder, generate_sanction_order_pdf, open_folder_native};
use crate::AppState;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub fn get_dashboard_stats(
    state: State<'_, AppState>,
    financial_year: String,
) -> Result<DashboardStats, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::get_dashboard_stats(&conn, &financial_year)
}

#[tauri::command]
pub fn list_financial_years(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_financial_years(&conn)
}

#[tauri::command]
pub fn list_hoas(state: State<'_, AppState>) -> Result<Vec<HoaMaster>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_hoas(&conn)
}

#[tauri::command]
pub fn upsert_hoa(state: State<'_, AppState>, hoa: HoaMaster) -> Result<HoaMaster, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::upsert_hoa(&conn, &hoa)
}

#[tauri::command]
pub fn delete_hoa(state: State<'_, AppState>, hoa_accounting: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::delete_hoa(&conn, &hoa_accounting)
}

#[tauri::command]
pub fn sanitize_hoa_input(raw: String) -> String {
    sanitize_hoa(&raw)
}

#[tauri::command]
pub fn amount_to_words(amount: f64) -> String {
    rupees_to_words(amount)
}

#[tauri::command]
pub fn preview_allotment_file(
    file_path: String,
    override_fy: Option<String>,
) -> Result<PdfParsePreview, String> {
    let path = Path::new(&file_path);
    if !path.exists() {
        return Err(format!("File not found: {}", file_path));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "csv" {
        parse_allotment_csv(path, override_fy.as_deref())
    } else {
        parse_wbifms_pdf(path, override_fy.as_deref())
    }
}

#[tauri::command]
pub fn commit_parsed_allotments(
    state: State<'_, AppState>,
    records: Vec<ParsedAllotmentRow>,
    warnings: Vec<String>,
) -> Result<AllotmentImportSummary, String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    db::upsert_parsed_allotments(&mut conn, &records, warnings)
}

#[tauri::command]
pub fn add_manual_allotment(
    state: State<'_, AppState>,
    input: ManualAllotmentInput,
) -> Result<AllotmentRecord, String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    db::add_manual_allotment(&mut conn, &input)
}

#[tauri::command]
pub fn list_allotments(
    state: State<'_, AppState>,
    financial_year: Option<String>,
    hoa_accounting: Option<String>,
) -> Result<Vec<AllotmentRecord>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_allotments(&conn, financial_year.as_deref(), hoa_accounting.as_deref())
}

#[tauri::command]
pub fn create_bill(
    state: State<'_, AppState>,
    request: CreateBillRequest,
) -> Result<BillDetail, String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    db::create_bill(&mut conn, &request)
}

#[tauri::command]
pub fn list_bills(
    state: State<'_, AppState>,
    financial_year: Option<String>,
) -> Result<Vec<BillSummary>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_bills(&conn, financial_year.as_deref())
}

#[tauri::command]
pub fn get_bill_detail(state: State<'_, AppState>, bill_no: String) -> Result<BillDetail, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::get_bill_detail(&conn, &bill_no)
}

#[tauri::command]
pub fn delete_bill(state: State<'_, AppState>, bill_no: String) -> Result<(), String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    db::delete_bill(&mut conn, &bill_no)
}

#[tauri::command]
pub fn generate_sanction_pdf(
    state: State<'_, AppState>,
    bill_no: String,
) -> Result<SanctionPdfResult, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let bill = db::get_bill_detail(&conn, &bill_no)?;
    let settings = db::get_settings(&conn)?;
    generate_sanction_order_pdf(&bill, &settings)
}

#[tauri::command]
pub fn open_bill_folder(state: State<'_, AppState>, bill_no: String) -> Result<String, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let bill = db::get_bill_detail(&conn, &bill_no)?;
    let settings = db::get_settings(&conn)?;
    let folder = ensure_bill_folder(
        &settings.output_base_dir,
        &bill.financial_year,
        &bill.bill_no,
    )?;
    let folder_str = folder.display().to_string();
    open_folder_native(&folder_str)?;
    Ok(folder_str)
}

#[tauri::command]
pub fn export_closing_balance_excel(
    state: State<'_, AppState>,
    financial_year: String,
    output_path: String,
) -> Result<String, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let settings = db::get_settings(&conn)?;
    let stats = db::get_dashboard_stats(&conn, &financial_year)?;
    let allotments = db::list_allotments(&conn, Some(&financial_year), None)?;
    export_closing_balance_xlsx(
        Path::new(&output_path),
        &settings.office_name,
        &financial_year,
        &stats.hoa_balances,
        &allotments,
    )
}

#[tauri::command]
pub fn export_bill_register_excel(
    state: State<'_, AppState>,
    financial_year: String,
    output_path: String,
) -> Result<String, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let settings = db::get_settings(&conn)?;
    let bills = db::list_bills(&conn, Some(&financial_year))?;
    export_bill_register_xlsx(
        Path::new(&output_path),
        &settings.office_name,
        &financial_year,
        &bills,
    )
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::get_settings(&conn)
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    let mut conn = state.db.lock().map_err(|e| e.to_string())?;
    db::save_settings(&mut conn, &settings)
}

#[tauri::command]
pub fn get_database_path(state: State<'_, AppState>) -> String {
    state.db_path.display().to_string()
}

#[tauri::command]
pub fn backup_database(state: State<'_, AppState>, dest_path: String) -> Result<String, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    // Flush WAL into main db file before copying
    conn.execute_batch("PRAGMA wal_checkpoint(FULL);")
        .map_err(|e| format!("WAL checkpoint failed: {}", e))?;
    std::fs::copy(&state.db_path, &dest_path)
        .map_err(|e| format!("Failed copying database backup: {}", e))?;
    Ok(dest_path)
}
