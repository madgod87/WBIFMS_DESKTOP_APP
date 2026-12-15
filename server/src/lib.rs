pub mod access_import;
pub mod api;
pub mod bill_excel;
pub mod db;
pub mod excel_export;
pub mod models;
pub mod pdf_parser;
pub mod rupees_to_words;
pub mod sanction_pdf;
pub mod server_ctrl;
pub mod tray;

use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
}
