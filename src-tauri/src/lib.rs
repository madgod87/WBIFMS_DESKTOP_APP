pub mod commands;
pub mod db;
pub mod excel_export;
pub mod models;
pub mod pdf_parser;
pub mod rupees_to_words;
pub mod sanction_pdf;

use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .expect("Unable to resolve app_data_dir");
            let db_path = app_dir.join("wbifms.db");
            let conn = db::open_and_init_db(&db_path)
                .expect("Failed to initialize WBIFMS SQLite database");

            app.manage(AppState {
                db: Mutex::new(conn),
                db_path,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_stats,
            commands::list_financial_years,
            commands::list_hoas,
            commands::upsert_hoa,
            commands::delete_hoa,
            commands::sanitize_hoa_input,
            commands::amount_to_words,
            commands::preview_allotment_file,
            commands::commit_parsed_allotments,
            commands::add_manual_allotment,
            commands::list_allotments,
            commands::create_bill,
            commands::list_bills,
            commands::get_bill_detail,
            commands::delete_bill,
            commands::generate_sanction_pdf,
            commands::open_bill_folder,
            commands::export_closing_balance_excel,
            commands::export_bill_register_excel,
            commands::get_settings,
            commands::save_settings,
            commands::get_database_path,
            commands::backup_database,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WBIFMS Tauri application");
}
