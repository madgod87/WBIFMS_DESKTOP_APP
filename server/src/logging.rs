//! File-backed diagnostic logger and native fatal-error dialog for GUI builds.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

pub fn init_logging(data_dir: &Path) {
    let log_dir = data_dir.join("logs");
    let _ = fs::create_dir_all(&log_dir);
    let path = log_dir.join("app.log");
    if let Ok(mut guard) = LOG_PATH.lock() {
        *guard = Some(path);
    }
    log_line("INFO", "WBIFMS Desktop starting up.");
}

pub fn log_line(level: &str, message: &str) {
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = format!("[{}] [{}] {}\n", ts, level, message);
    eprint!("{}", formatted);

    let path_opt = LOG_PATH.lock().ok().and_then(|g| g.clone());
    let Some(path) = path_opt else {
        return;
    };

    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() >= MAX_LOG_BYTES {
            let old = path.with_extension("log.old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&path, &old);
        }
    }

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(formatted.as_bytes());
    }
}

pub fn log_info(message: &str) {
    log_line("INFO", message);
}

pub fn log_warn(message: &str) {
    log_line("WARN", message);
}

pub fn log_error(message: &str) {
    log_line("ERROR", message);
}

/// Displays a native Windows error dialog when `windows_subsystem = "windows"` hides stdout/stderr.
pub fn show_fatal_error(title: &str, message: &str) {
    log_error(&format!("{}: {}", title, message));
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

        let wide_title: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();
        let wide_msg: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                wide_msg.as_ptr(),
                wide_title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
