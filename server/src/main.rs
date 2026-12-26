#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wbifms_desktop_lib::db;
use wbifms_desktop_lib::logging;
use wbifms_desktop_lib::server_ctrl::ServerController;
use wbifms_desktop_lib::single_instance;
use wbifms_desktop_lib::tray::run_tray_loop;
use wbifms_desktop_lib::AppState;

fn resolve_db_path() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("in", "gov.wb", "wbifms-desktop") {
        return proj.data_local_dir().join("wbifms.db");
    }
    PathBuf::from("wbifms.db")
}

fn main() {
    let default_db_path = resolve_db_path();
    let base_data_dir = default_db_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    logging::init_logging(&base_data_dir);

    // Single-instance check: open the already-running instance in the browser instead of spawning a duplicate.
    if let Some(existing_url) = single_instance::detect_existing_instance(&base_data_dir) {
        logging::log_info(&format!(
            "Existing WBIFMS server detected at {}. Opening browser tab.",
            existing_url
        ));
        let _ = open::that_detached(&existing_url);
        return;
    }

    let reg = wbifms_desktop_lib::profiles::load_registry(&base_data_dir, &default_db_path);
    let db_path = reg
        .profiles
        .iter()
        .find(|p| p.id == reg.active_id)
        .map(|p| PathBuf::from(&p.db_path))
        .unwrap_or_else(|| default_db_path.clone());

    let conn = match db::open_and_init_db(&db_path) {
        Ok(c) => c,
        Err(err) => {
            logging::show_fatal_error(
                "WBIFMS Database Error",
                &format!(
                    "Failed to initialize SQLite database at:\n{}\n\nDetails: {}",
                    db_path.display(),
                    err
                ),
            );
            std::process::exit(1);
        }
    };

    if let Err(err) = db::run_daily_auto_backup(&conn, false) {
        logging::log_warn(&format!("Daily auto-backup warning: {}", err));
    }

    let read_conn = wbifms_desktop_lib::open_read_only_conn(&db_path).ok();
    let app_state = Arc::new(AppState {
        db: Mutex::new(conn),
        read_db: Mutex::new(read_conn),
        db_path: Mutex::new(db_path),
        base_data_dir: base_data_dir.clone(),
        default_db_path,
    });

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(err) => {
            logging::show_fatal_error(
                "WBIFMS Runtime Error",
                &format!("Failed building async runtime: {}", err),
            );
            std::process::exit(1);
        }
    };

    let ctrl = Arc::new(ServerController::new(rt.handle().clone(), app_state));
    let status = match ctrl.start() {
        Ok(s) => s,
        Err(err) => {
            logging::show_fatal_error(
                "WBIFMS Server Error",
                &format!("Failed starting local HTTP server: {}", err),
            );
            std::process::exit(1);
        }
    };

    let _instance_guard = match single_instance::write_instance_lock(&base_data_dir, status.port) {
        Ok(g) => Some(g),
        Err(err) => {
            logging::log_warn(&format!("Could not write instance lock file: {}", err));
            None
        }
    };

    logging::log_info(&format!("WBIFMS Local Server running at {}", status.url));

    if let Err(err) = open::that_detached(&status.url) {
        logging::log_warn(&format!(
            "Could not auto-open browser ({}): {}",
            status.url, err
        ));
    }

    run_tray_loop(ctrl, &rt);
}
