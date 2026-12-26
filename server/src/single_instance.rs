//! Lightweight single-instance guard using a PID + port lock file in the data directory.
//! If an existing WBIFMS server responds to `GET /api/health`, returns its URL so the second
//! launch can simply open the browser tab instead of starting a duplicate server on another port.

use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct InstanceGuard {
    lock_path: PathBuf,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.lock_path);
    }
}

pub fn detect_existing_instance(data_dir: &Path) -> Option<String> {
    let lock_path = data_dir.join("wbifms-server.lock");
    let raw = fs::read_to_string(&lock_path).ok()?;
    let port: u16 = raw
        .lines()
        .find_map(|l| l.strip_prefix("port="))
        .and_then(|v| v.trim().parse().ok())?;

    if probe_health(port) {
        Some(format!("http://127.0.0.1:{}", port))
    } else {
        // Stale lock file from a crashed/killed process
        let _ = fs::remove_file(&lock_path);
        None
    }
}

pub fn write_instance_lock(data_dir: &Path, port: u16) -> Result<InstanceGuard, String> {
    fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let lock_path = data_dir.join("wbifms-server.lock");
    let body = format!("pid={}\nport={}\n", std::process::id(), port);
    fs::write(&lock_path, body).map_err(|e| e.to_string())?;
    Ok(InstanceGuard { lock_path })
}

fn probe_health(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(350)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let req = format!(
        "GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        port
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    resp.contains("\"status\":\"ok\"") || resp.contains("\"status\": \"ok\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_lock_file_is_ignored_and_cleaned() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_lock_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::create_dir_all(&dir);
        let lock = dir.join("wbifms-server.lock");
        fs::write(&lock, "pid=999999\nport=18499\n").unwrap();
        assert_eq!(detect_existing_instance(&dir), None);
        assert!(!lock.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
