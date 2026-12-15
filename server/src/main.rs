#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wbifms_desktop_lib::db;
use wbifms_desktop_lib::server_ctrl::ServerController;
use wbifms_desktop_lib::tray::run_tray_loop;
use wbifms_desktop_lib::AppState;

fn resolve_db_path() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("in", "gov.wb", "wbifms-desktop") {
        return proj.data_local_dir().join("wbifms.db");
    }
    PathBuf::from("wbifms.db")
}

fn main() {
    let db_path = resolve_db_path();
    let conn = db::open_and_init_db(&db_path)
        .expect("Failed to initialize WBIFMS SQLite database");

    if let Err(err) = db::run_daily_auto_backup(&conn, false) {
        eprintln!("Daily auto-backup warning: {}", err);
    }

    let app_state = Arc::new(AppState {
        db: Mutex::new(conn),
        db_path,
    });

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed building Tokio async runtime");

    let ctrl = Arc::new(ServerController::new(rt.handle().clone(), app_state));
    let status = ctrl
        .start()
        .expect("Failed starting WBIFMS local HTTP server");

    println!("WBIFMS Local Server running at {}", status.url);

    // Open the web app in the user's default browser automatically
    if let Err(err) = open::that_detached(&status.url) {
        eprintln!("Could not auto-open browser ({}): {}", status.url, err);
    }

    run_tray_loop(ctrl, &rt);
}
