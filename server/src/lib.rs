pub mod access_import;
pub mod accounting;
pub mod allotment_pdf_matcher;
pub mod api;
pub mod audit_pack;
pub mod auth;
pub mod bill_excel;
pub mod challans;
pub mod db;
pub mod eb02_parser;
pub mod encrypted_backup;
pub mod excel_export;
pub mod file_movement;
pub mod gdrive;
pub mod logging;
pub mod migrations;
pub mod models;
pub mod pdf_parser;
pub mod profiles;
pub mod pure_pdf;
pub mod report_pdf;
pub mod rupees_to_words;
pub mod sanction_pdf;
pub mod server_ctrl;
pub mod single_instance;
pub mod supabase;
#[cfg(not(target_os = "android"))]
pub mod tray;
pub mod undo;
pub mod vendors;
pub mod zip_bundle;

use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub fn open_read_only_conn(db_path: &Path) -> Result<Connection, String> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Failed opening read-only SQLite connection: {}", e))?;
    let _ = conn.execute_batch("PRAGMA query_only = ON; PRAGMA cache_size = -8000;");
    Ok(conn)
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub read_db: Mutex<Option<Connection>>,
    pub db_path: Mutex<PathBuf>,
    pub base_data_dir: PathBuf,
    pub default_db_path: PathBuf,
}

impl AppState {
    pub fn current_db_path(&self) -> PathBuf {
        self.db_path
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| self.default_db_path.clone())
    }
}
