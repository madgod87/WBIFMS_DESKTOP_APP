#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use wbifms_desktop_lib::db;
use wbifms_desktop_lib::logging;
use wbifms_desktop_lib::server_ctrl::ServerController;
use wbifms_desktop_lib::single_instance;
use wbifms_desktop_lib::AppState;

struct DesktopState {
    server_ctrl: Arc<ServerController>,
    server_port: u16,
    window_counter: AtomicUsize,
    _instance_guard: Mutex<Option<single_instance::InstanceGuard>>,
}

fn resolve_db_path() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("in", "gov.wb", "wbifms-desktop") {
        return proj.data_local_dir().join("wbifms.db");
    }
    PathBuf::from("wbifms.db")
}

fn is_allowed_local_url(raw: &str, expected_port: u16) -> bool {
    let prefix_http = format!("http://127.0.0.1:{}/", expected_port);
    let exact_http = format!("http://127.0.0.1:{}", expected_port);
    raw == exact_http || raw.starts_with(&prefix_http)
}

#[tauri::command]
async fn pick_download_folder(
    app: tauri::AppHandle,
    initial_dir: Option<String>,
) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut builder = app.dialog().file().set_title("Choose Download Folder for WBIFMS Exports");
    if let Some(dir) = initial_dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(dir);
        if p.exists() {
            builder = builder.set_directory(p);
        }
    }
    builder.pick_folder(move |folder| {
        let out = folder.map(|f| f.to_string());
        let _ = tx.send(out);
    });
    rx.await
        .map_err(|_| "Folder selection dialog closed unexpectedly.".to_string())
}

#[tauri::command]
async fn open_new_window(
    app: tauri::AppHandle,
    state: tauri::State<'_, DesktopState>,
    url: String,
    title: Option<String>,
) -> Result<(), String> {
    let parsed_url = url.trim().to_string();
    if !is_allowed_local_url(&parsed_url, state.server_port) {
        return Err("Refused to open non-local URL in a WBIFMS app window.".into());
    }
    let parsed = tauri::Url::parse(&parsed_url)
        .map_err(|e| format!("Invalid window URL: {}", e))?;
    let idx = state.window_counter.fetch_add(1, Ordering::Relaxed);
    let label = format!("wbifms-win-{}", idx);
    let win_title = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("WBIFMS Bill & Allotment Manager");

    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(parsed))
        .title(win_title)
        .inner_size(1240.0, 800.0)
        .min_inner_size(760.0, 540.0)
        .resizable(true)
        .center()
        .build()
        .map_err(|e| format!("Failed opening new window: {}", e))?;
    Ok(())
}

fn main() {
    let default_db_path = resolve_db_path();
    let base_data_dir = default_db_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    logging::init_logging(&base_data_dir);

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

    let instance_guard = single_instance::write_instance_lock(&base_data_dir, status.port).ok();
    let server_port = status.port;
    let shell_url_str = format!("http://127.0.0.1:{}/?shell=1", server_port);

    let desktop_state = DesktopState {
        server_ctrl: ctrl.clone(),
        server_port,
        window_counter: AtomicUsize::new(1),
        _instance_guard: Mutex::new(instance_guard),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(desktop_state)
        .invoke_handler(tauri::generate_handler![
            pick_download_folder,
            open_new_window
        ])
        .setup(move |app| {
            let parsed = tauri::Url::parse(&shell_url_str)
                .map_err(|e| format!("Invalid startup URL: {}", e))?;
            let _win = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(parsed))
                .title("WBIFMS Bill & Allotment Manager")
                .inner_size(1320.0, 840.0)
                .min_inner_size(760.0, 540.0)
                .resizable(true)
                .center()
                .on_new_window(move |url, _features| {
                    let s = url.to_string();
                    if is_allowed_local_url(&s, server_port) {
                        tauri::webview::NewWindowResponse::Allow
                    } else {
                        let _ = open::that_detached(&s);
                        tauri::webview::NewWindowResponse::Deny
                    }
                })
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed building WBIFMS Tauri desktop application");

    app.run(move |app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(st) = app_handle.try_state::<DesktopState>() {
                st.server_ctrl.stop();
                if let Ok(mut g) = st._instance_guard.lock() {
                    *g = None;
                }
            }
        }
    });
}
