//! Offline-first Google Drive API v3 backup & sync engine using OAuth 2.0 + PKCE.
//!
//! Shared identically across Windows/Linux standalone server (`wbifms-desktop`),
//! Tauri desktop (`wbifms-tauri`), and Tauri Android.
//!
//! - Config & OAuth tokens live strictly in `<base_data_dir>/gdrive_config.json`
//!   (never included in backup bundles, never logged, never returned raw to the frontend).
//! - Backup payloads are checkpointed `.zip` bundles (`wbifms.db` + `allotment_pdfs/` + `profiles.json`),
//!   optionally encrypted with `WBENC2` (AES-256-GCM).
//! - Uses a small `wbifms_sync_meta.json` manifest alongside `last_synced_sha256` for
//!   safe 3-way conflict detection instead of silently overwriting divergent edits.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const CONFIG_FILENAME: &str = "gdrive_config.json";
const META_FILENAME: &str = "wbifms_sync_meta.json";
const DRIVE_FOLDER_NAME: &str = "WBIFMS Backups";
const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v2/userinfo";
const DRIVE_FILES_API: &str = "https://www.googleapis.com/drive/v3/files";
const DRIVE_UPLOAD_API: &str = "https://www.googleapis.com/upload/drive/v3/files";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GdriveConfig {
    pub client_id: String,
    pub client_secret: String,
    /// Either "drive.appdata" (hidden app-private folder), "drive.file" (visible WBIFMS Backups folder),
    /// or "drive.readonly" (download-only Viewer mode reading from `shared_folder_id`).
    pub scope: String,
    pub auto_fetch_on_open: bool,
    pub auto_backup_on_change: bool,
    pub encrypt_cloud_backup: bool,
    pub keep_snapshots: usize,
    pub device_id: String,
    pub account_email: String,
    pub access_token: String,
    pub refresh_token: String,
    pub token_expires_at: i64,
    pub last_synced_sha256: String,
    pub last_synced_at: String,
    pub last_cloud_file_id: String,
    pub drive_folder_id: String,
    pub shared_folder_id: String,
}

impl Default for GdriveConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            client_secret: String::new(),
            scope: "drive.appdata".to_string(),
            auto_fetch_on_open: true,
            auto_backup_on_change: true,
            encrypt_cloud_backup: false,
            keep_snapshots: 5,
            device_id: generate_random_id("dev"),
            account_email: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            token_expires_at: 0,
            last_synced_sha256: String::new(),
            last_synced_at: String::new(),
            last_cloud_file_id: String::new(),
            drive_folder_id: String::new(),
            shared_folder_id: String::new(),
        }
    }
}

/// Safe public status returned to the frontend (never exposes raw tokens or client secret).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GdrivePublicStatus {
    pub configured: bool,
    pub connected: bool,
    pub client_id: String,
    pub has_client_secret: bool,
    pub scope: String,
    pub auto_fetch_on_open: bool,
    pub auto_backup_on_change: bool,
    pub encrypt_cloud_backup: bool,
    pub keep_snapshots: usize,
    pub device_id: String,
    pub account_email: String,
    pub last_synced_at: String,
    pub last_synced_sha256: String,
    pub last_cloud_file_id: String,
    pub drive_folder_id: String,
    pub shared_folder_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveGdriveConfigRequest {
    pub client_id: String,
    /// If None, keeps existing stored client_secret; if Some(""), clears it.
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub scope: String,
    #[serde(default = "default_true")]
    pub auto_fetch_on_open: bool,
    #[serde(default = "default_true")]
    pub auto_backup_on_change: bool,
    #[serde(default)]
    pub encrypt_cloud_backup: bool,
    #[serde(default = "default_keep")]
    pub keep_snapshots: usize,
    #[serde(default)]
    pub shared_folder_id: Option<String>,
}

fn default_true() -> bool {
    true
}
fn default_keep() -> usize {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudSyncMeta {
    pub version: u32,
    pub updated_at: String,
    pub device_id: String,
    pub file_id: String,
    pub filename: String,
    pub sha256: String,
    pub size_bytes: usize,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudSnapshotInfo {
    pub file_id: String,
    pub name: String,
    pub modified_time: String,
    pub size_bytes: u64,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStartResponse {
    pub auth_url: String,
    pub redirect_uri: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCheckResponse {
    /// "disabled" | "offline" | "no_remote" | "up_to_date" | "fetched" | "needs_password" | "conflict" | "error"
    pub state: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_meta: Option<CloudSyncMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupUploadResponse {
    pub meta: CloudSyncMeta,
    pub pruned_count: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
struct PendingOAuth {
    state: String,
    code_verifier: String,
    redirect_uri: String,
    created_at: i64,
}

fn pending_oauth_slot() -> &'static Mutex<Option<PendingOAuth>> {
    static SLOT: OnceLock<Mutex<Option<PendingOAuth>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

pub fn config_path(base_data_dir: &Path) -> PathBuf {
    base_data_dir.join(CONFIG_FILENAME)
}

pub fn load_config(base_data_dir: &Path) -> GdriveConfig {
    let path = config_path(base_data_dir);
    let Ok(raw) = fs::read_to_string(&path) else {
        return GdriveConfig::default();
    };
    let mut cfg: GdriveConfig = serde_json::from_str(&raw).unwrap_or_default();
    if cfg.device_id.trim().is_empty() {
        cfg.device_id = generate_random_id("dev");
    }
    cfg.scope = normalize_scope(&cfg.scope).to_string();
    cfg.keep_snapshots = cfg.keep_snapshots.clamp(1, 20);
    cfg
}

pub fn save_config(base_data_dir: &Path, cfg: &GdriveConfig) -> Result<(), String> {
    fs::create_dir_all(base_data_dir).map_err(|e| format!("Failed creating data dir: {}", e))?;
    let json = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    let path = config_path(base_data_dir);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Failed writing gdrive config: {}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(perms) = fs::metadata(&tmp).map(|m| m.permissions()) {
            let mut p = perms;
            p.set_mode(0o600);
            let _ = fs::set_permissions(&tmp, p);
        }
    }
    fs::rename(&tmp, &path).map_err(|e| format!("Failed finalizing gdrive config: {}", e))?;
    Ok(())
}

pub fn public_status(cfg: &GdriveConfig) -> GdrivePublicStatus {
    GdrivePublicStatus {
        configured: !cfg.client_id.trim().is_empty(),
        connected: !cfg.refresh_token.trim().is_empty() || !cfg.access_token.trim().is_empty(),
        client_id: cfg.client_id.clone(),
        has_client_secret: !cfg.client_secret.trim().is_empty(),
        scope: normalize_scope(&cfg.scope).to_string(),
        auto_fetch_on_open: cfg.auto_fetch_on_open,
        auto_backup_on_change: cfg.auto_backup_on_change,
        encrypt_cloud_backup: cfg.encrypt_cloud_backup,
        keep_snapshots: cfg.keep_snapshots.clamp(1, 20),
        device_id: cfg.device_id.clone(),
        account_email: cfg.account_email.clone(),
        last_synced_at: cfg.last_synced_at.clone(),
        last_synced_sha256: cfg.last_synced_sha256.clone(),
        last_cloud_file_id: cfg.last_cloud_file_id.clone(),
        drive_folder_id: cfg.drive_folder_id.clone(),
        shared_folder_id: cfg.shared_folder_id.clone(),
    }
}

pub fn extract_folder_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(idx) = trimmed.find("/folders/") {
        let after = &trimmed[idx + "/folders/".len()..];
        let id = after
            .split(|c: char| c == '?' || c == '/' || c == '#' || c == '&')
            .next()
            .unwrap_or("");
        return id.trim().replace('\'', "");
    }
    if let Some(idx) = trimmed.find("id=") {
        let after = &trimmed[idx + "id=".len()..];
        let id = after
            .split(|c: char| c == '&' || c == '#' || c == '/')
            .next()
            .unwrap_or("");
        return id.trim().replace('\'', "");
    }
    trimmed.replace('\'', "")
}

pub fn update_settings(
    base_data_dir: &Path,
    req: &SaveGdriveConfigRequest,
) -> Result<GdrivePublicStatus, String> {
    let mut cfg = load_config(base_data_dir);
    let new_scope = normalize_scope(&req.scope).to_string();
    let scope_changed = new_scope != cfg.scope;
    let client_changed = req.client_id.trim() != cfg.client_id.trim();

    cfg.client_id = req.client_id.trim().to_string();
    if let Some(secret) = req.client_secret.as_deref() {
        cfg.client_secret = secret.trim().to_string();
    }
    if let Some(shared) = req.shared_folder_id.as_deref() {
        cfg.shared_folder_id = extract_folder_id(shared);
    }
    cfg.scope = new_scope.clone();
    cfg.auto_fetch_on_open = req.auto_fetch_on_open;
    cfg.auto_backup_on_change = if new_scope == "drive.readonly" {
        false
    } else {
        req.auto_backup_on_change
    };
    cfg.encrypt_cloud_backup = req.encrypt_cloud_backup;
    cfg.keep_snapshots = req.keep_snapshots.clamp(1, 20);

    // If OAuth scope or client ID changed, clear stale tokens so the user reconnects cleanly.
    if scope_changed || client_changed {
        cfg.access_token.clear();
        cfg.refresh_token.clear();
        cfg.token_expires_at = 0;
        cfg.account_email.clear();
        cfg.drive_folder_id.clear();
    }

    save_config(base_data_dir, &cfg)?;
    Ok(public_status(&cfg))
}

pub fn disconnect(base_data_dir: &Path) -> Result<GdrivePublicStatus, String> {
    let mut cfg = load_config(base_data_dir);
    cfg.access_token.clear();
    cfg.refresh_token.clear();
    cfg.token_expires_at = 0;
    cfg.account_email.clear();
    cfg.drive_folder_id.clear();
    save_config(base_data_dir, &cfg)?;
    Ok(public_status(&cfg))
}

pub fn normalize_scope(raw: &str) -> &'static str {
    let s = raw.trim().to_ascii_lowercase();
    if s == "drive.file" {
        "drive.file"
    } else if s == "drive.readonly" {
        "drive.readonly"
    } else {
        "drive.appdata"
    }
}

fn generate_random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    if getrandom::getrandom(&mut buf).is_err() {
        let now = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let mut h = Sha256::new();
        h.update(now.to_le_bytes());
        h.update(std::process::id().to_le_bytes());
        let d = h.finalize();
        for i in 0..len {
            buf[i] = d[i % d.len()];
        }
    }
    buf
}

fn generate_random_id(prefix: &str) -> String {
    let b = generate_random_bytes(8);
    let hex: String = b.iter().map(|v| format!("{:02x}", v)).collect();
    format!("{}-{}", prefix, hex)
}

pub fn compute_pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn urldecode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Ok(h1), Ok(h2)) = (
                std::str::from_utf8(&bytes[i + 1..i + 3]),
                Ok::<(), ()>(()),
            ) {
                let _ = h2;
                if let Ok(v) = u8::from_str_radix(h1, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Parses either a raw OAuth authorization code or a full callback URL containing `?code=...&state=...`.
pub fn parse_code_and_state(input: &str) -> Result<(String, Option<String>), String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Authorization code is empty.".into());
    }
    if let Some(q_idx) = trimmed.find('?') {
        let query = &trimmed[q_idx + 1..].split('#').next().unwrap_or("");
        let mut code = None;
        let mut state = None;
        for pair in query.split('&') {
            let mut kv = pair.splitn(2, '=');
            let k = kv.next().unwrap_or("");
            let v = kv.next().unwrap_or("");
            if k == "code" {
                code = Some(urldecode(v));
            } else if k == "state" {
                state = Some(urldecode(v));
            }
        }
        let code = code
            .filter(|c| !c.trim().is_empty())
            .ok_or_else(|| "No 'code' parameter found in pasted callback URL.".to_string())?;
        Ok((code, state))
    } else {
        Ok((trimmed.to_string(), None))
    }
}

pub fn begin_oauth_flow(
    base_data_dir: &Path,
    redirect_uri: &str,
) -> Result<AuthStartResponse, String> {
    let cfg = load_config(base_data_dir);
    let client_id = cfg.client_id.trim();
    if client_id.is_empty() {
        return Err("Please enter and save your Google OAuth Client ID first.".into());
    }
    let clean_redirect = redirect_uri.trim().to_string();
    if clean_redirect.is_empty() {
        return Err("Redirect URI is required.".into());
    }

    let verifier = URL_SAFE_NO_PAD.encode(generate_random_bytes(32));
    let challenge = compute_pkce_challenge(&verifier);
    let state = URL_SAFE_NO_PAD.encode(generate_random_bytes(16));
    let scope_url = format!(
        "openid email https://www.googleapis.com/auth/{}",
        normalize_scope(&cfg.scope)
    );

    let auth_url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&code_challenge={}&code_challenge_method=S256&state={}",
        GOOGLE_AUTH_URL,
        urlencode(client_id),
        urlencode(&clean_redirect),
        urlencode(&scope_url),
        urlencode(&challenge),
        urlencode(&state),
    );

    let mut slot = pending_oauth_slot()
        .lock()
        .map_err(|_| "OAuth state lock poisoned.".to_string())?;
    *slot = Some(PendingOAuth {
        state: state.clone(),
        code_verifier: verifier,
        redirect_uri: clean_redirect.clone(),
        created_at: chrono::Utc::now().timestamp(),
    });

    Ok(AuthStartResponse {
        auth_url,
        redirect_uri: clean_redirect,
        state,
    })
}

fn http_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| format!("Failed creating HTTP client: {}", e))
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: i64,
}

#[derive(Deserialize)]
struct UserInfoResponse {
    #[serde(default)]
    email: String,
}

pub async fn complete_oauth_flow(
    base_data_dir: &Path,
    code: &str,
    incoming_state: Option<&str>,
) -> Result<GdrivePublicStatus, String> {
    let pending = {
        let mut slot = pending_oauth_slot()
            .lock()
            .map_err(|_| "OAuth state lock poisoned.".to_string())?;
        slot.take()
            .ok_or_else(|| "No pending Google sign-in flow found. Click 'Connect Google Drive' again.".to_string())?
    };

    if chrono::Utc::now().timestamp() - pending.created_at > 600 {
        return Err("Google sign-in session expired (10 min limit). Please try connecting again.".into());
    }
    if let Some(st) = incoming_state {
        if st != pending.state {
            return Err("OAuth state mismatch (possible CSRF). Please try connecting again.".into());
        }
    }

    let mut cfg = load_config(base_data_dir);
    let client = http_client(20)?;
    let mut form = vec![
        ("grant_type", "authorization_code".to_string()),
        ("code", code.trim().to_string()),
        ("client_id", cfg.client_id.trim().to_string()),
        ("redirect_uri", pending.redirect_uri),
        ("code_verifier", pending.code_verifier),
    ];
    if !cfg.client_secret.trim().is_empty() {
        form.push(("client_secret", cfg.client_secret.trim().to_string()));
    }

    let resp = client
        .post(GOOGLE_TOKEN_URL)
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("Failed contacting Google token server: {}", e))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Google token exchange failed: {}", body));
    }

    let tok: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid token JSON from Google: {}", e))?;

    cfg.access_token = tok.access_token.clone();
    if let Some(rt) = tok.refresh_token.filter(|s| !s.trim().is_empty()) {
        cfg.refresh_token = rt;
    }
    cfg.token_expires_at = chrono::Utc::now().timestamp() + tok.expires_in.max(60);
    cfg.drive_folder_id.clear();

    // Best-effort account email lookup
    if let Ok(u_resp) = client
        .get(GOOGLE_USERINFO_URL)
        .bearer_auth(&cfg.access_token)
        .send()
        .await
    {
        if u_resp.status().is_success() {
            if let Ok(info) = u_resp.json::<UserInfoResponse>().await {
                cfg.account_email = info.email;
            }
        }
    }

    save_config(base_data_dir, &cfg)?;
    Ok(public_status(&cfg))
}

async fn ensure_access_token(
    base_data_dir: &Path,
    cfg: &mut GdriveConfig,
    client: &Client,
) -> Result<String, String> {
    let now = chrono::Utc::now().timestamp();
    if !cfg.access_token.trim().is_empty() && cfg.token_expires_at > now + 60 {
        return Ok(cfg.access_token.clone());
    }
    if cfg.refresh_token.trim().is_empty() {
        return Err("Google Drive session expired. Please reconnect in Settings.".into());
    }

    let mut form = vec![
        ("grant_type", "refresh_token".to_string()),
        ("refresh_token", cfg.refresh_token.trim().to_string()),
        ("client_id", cfg.client_id.trim().to_string()),
    ];
    if !cfg.client_secret.trim().is_empty() {
        form.push(("client_secret", cfg.client_secret.trim().to_string()));
    }

    let resp = client
        .post(GOOGLE_TOKEN_URL)
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("Network error refreshing Google token: {}", e))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Failed refreshing Google Drive token: {}", body));
    }

    let tok: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid refresh token JSON: {}", e))?;

    cfg.access_token = tok.access_token.clone();
    cfg.token_expires_at = now + tok.expires_in.max(60);
    if let Some(rt) = tok.refresh_token.filter(|s| !s.trim().is_empty()) {
        cfg.refresh_token = rt;
    }
    save_config(base_data_dir, cfg)?;
    Ok(cfg.access_token.clone())
}

#[derive(Deserialize)]
struct DriveFileList {
    #[serde(default)]
    files: Vec<DriveFileEntry>,
}

#[derive(Deserialize, Clone)]
struct DriveFileEntry {
    id: String,
    name: String,
    #[serde(rename = "modifiedTime", default)]
    modified_time: String,
    #[serde(default)]
    size: Option<String>,
}

fn drive_space(cfg: &GdriveConfig) -> &'static str {
    if normalize_scope(&cfg.scope) == "drive.appdata" {
        "appDataFolder"
    } else {
        "drive"
    }
}

async fn ensure_parent_folder(
    base_data_dir: &Path,
    cfg: &mut GdriveConfig,
    client: &Client,
    token: &str,
) -> Result<String, String> {
    if normalize_scope(&cfg.scope) == "drive.appdata" {
        return Ok("appDataFolder".to_string());
    }
    if normalize_scope(&cfg.scope) == "drive.readonly" {
        let fid = extract_folder_id(&cfg.shared_folder_id);
        if fid.is_empty() {
            return Err("Enter the Shared WBIFMS Backups Folder ID (or Drive folder link) in Read-Only Viewer Mode.".into());
        }
        return Ok(fid);
    }
    if !cfg.drive_folder_id.trim().is_empty() {
        return Ok(cfg.drive_folder_id.clone());
    }

    let q = format!(
        "name = '{}' and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        DRIVE_FOLDER_NAME
    );
    let list_url = format!(
        "{}?spaces=drive&fields=files(id,name)&q={}",
        DRIVE_FILES_API,
        urlencode(&q)
    );
    let list_resp = client
        .get(&list_url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("Network error querying Drive folder: {}", e))?;
    if list_resp.status().is_success() {
        if let Ok(list) = list_resp.json::<DriveFileList>().await {
            if let Some(existing) = list.files.first() {
                cfg.drive_folder_id = existing.id.clone();
                let _ = save_config(base_data_dir, cfg);
                return Ok(existing.id.clone());
            }
        }
    }

    let meta = serde_json::json!({
        "name": DRIVE_FOLDER_NAME,
        "mimeType": "application/vnd.google-apps.folder"
    });
    let create_resp = client
        .post(DRIVE_FILES_API)
        .bearer_auth(token)
        .json(&meta)
        .send()
        .await
        .map_err(|e| format!("Failed creating WBIFMS Backups folder on Drive: {}", e))?;
    if !create_resp.status().is_success() {
        let body = create_resp.text().await.unwrap_or_default();
        return Err(format!("Drive folder creation failed: {}", body));
    }
    let created: DriveFileEntry = create_resp
        .json()
        .await
        .map_err(|e| format!("Invalid folder JSON: {}", e))?;
    cfg.drive_folder_id = created.id.clone();
    let _ = save_config(base_data_dir, cfg);
    Ok(created.id)
}

async fn find_file_in_parent(
    client: &Client,
    token: &str,
    space: &str,
    parent_id: &str,
    filename: &str,
) -> Result<Option<DriveFileEntry>, String> {
    let safe_parent = parent_id.replace('\'', "");
    let q = if space == "appDataFolder" {
        format!("name = '{}' and trashed = false", filename)
    } else {
        format!(
            "name = '{}' and '{}' in parents and trashed = false",
            filename, safe_parent
        )
    };
    let shared_flags = if space == "appDataFolder" {
        ""
    } else {
        "&supportsAllDrives=true&includeItemsFromAllDrives=true"
    };
    let url = format!(
        "{}?spaces={}&fields=files(id,name,modifiedTime,size)&q={}{}",
        DRIVE_FILES_API,
        space,
        urlencode(&q),
        shared_flags
    );
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("Network error querying Drive file: {}", e))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Drive query failed: {}", body));
    }
    let list: DriveFileList = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.files.into_iter().next())
}

fn build_multipart_body(boundary: &str, metadata_json: &str, content_type: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(metadata_json.len() + bytes.len() + 256);
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(b"Content-Type: application/json; charset=UTF-8\r\n\r\n");
    body.extend_from_slice(metadata_json.as_bytes());
    body.extend_from_slice(format!("\r\n--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", content_type).as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());
    body
}

async fn upload_drive_file(
    client: &Client,
    token: &str,
    existing_file_id: Option<&str>,
    parent_id: &str,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<DriveFileEntry, String> {
    let boundary = format!("wbifms_boundary_{}", generate_random_id("b"));
    let meta = if existing_file_id.is_some() {
        serde_json::json!({ "name": filename }).to_string()
    } else {
        serde_json::json!({
            "name": filename,
            "parents": [parent_id]
        })
        .to_string()
    };
    let body = build_multipart_body(&boundary, &meta, content_type, bytes);
    let url = if let Some(fid) = existing_file_id {
        format!("{}/{}?uploadType=multipart&fields=id,name,modifiedTime,size", DRIVE_UPLOAD_API, fid)
    } else {
        format!("{}?uploadType=multipart&fields=id,name,modifiedTime,size", DRIVE_UPLOAD_API)
    };
    let req = if existing_file_id.is_some() {
        client.patch(&url)
    } else {
        client.post(&url)
    };
    let resp = req
        .bearer_auth(token)
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/related; boundary={}", boundary),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Network error uploading to Drive: {}", e))?;
    if !resp.status().is_success() {
        let err_body = resp.text().await.unwrap_or_default();
        return Err(format!("Google Drive upload failed: {}", err_body));
    }
    resp.json::<DriveFileEntry>()
        .await
        .map_err(|e| format!("Invalid upload JSON from Drive: {}", e))
}

async fn download_drive_file(client: &Client, token: &str, file_id: &str) -> Result<Vec<u8>, String> {
    let url = format!("{}/{}?alt=media", DRIVE_FILES_API, file_id);
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("Network error downloading from Drive: {}", e))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Google Drive download failed: {}", body));
    }
    resp.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| format!("Failed reading Drive download stream: {}", e))
}

pub fn build_sync_bundle_bytes(
    db_bytes: &[u8],
    db_path: &Path,
    base_data_dir: &Path,
) -> Result<(Vec<u8>, String), String> {
    let mut entries: Vec<(String, Vec<u8>)> = vec![("wbifms.db".to_string(), db_bytes.to_vec())];

    let pdf_dir = crate::db::allotment_pdfs_dir(db_path);
    if pdf_dir.is_dir() {
        if let Ok(read_dir) = fs::read_dir(&pdf_dir) {
            let mut pdf_files: Vec<PathBuf> = read_dir
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect();
            pdf_files.sort();
            for p in pdf_files {
                if let (Some(name), Ok(data)) = (p.file_name().and_then(|s| s.to_str()), fs::read(&p)) {
                    entries.push((format!("allotment_pdfs/{}", name), data));
                }
            }
        }
    }

    let profiles_path = base_data_dir.join("profiles.json");
    if profiles_path.is_file() {
        if let Ok(data) = fs::read(&profiles_path) {
            entries.push(("profiles.json".to_string(), data));
        }
    }

    let refs: Vec<(&str, &[u8])> = entries.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    let zip_bytes = crate::zip_bundle::build_zip_archive(&refs)?;
    let hash = sha256_hex(db_bytes);
    Ok((zip_bytes, hash))
}

pub async fn fetch_remote_meta(
    base_data_dir: &Path,
    timeout_secs: u64,
) -> Result<(Option<CloudSyncMeta>, GdriveConfig, Client, String, String), String> {
    let mut cfg = load_config(base_data_dir);
    if cfg.refresh_token.trim().is_empty() && cfg.access_token.trim().is_empty() {
        return Err("Google Drive is not connected.".into());
    }
    let client = http_client(timeout_secs)?;
    let token = ensure_access_token(base_data_dir, &mut cfg, &client).await?;
    let space = drive_space(&cfg).to_string();
    let parent_id = ensure_parent_folder(base_data_dir, &mut cfg, &client, &token).await?;
    let Some(entry) = find_file_in_parent(&client, &token, &space, &parent_id, META_FILENAME).await? else {
        return Ok((None, cfg, client, token, parent_id));
    };
    let bytes = download_drive_file(&client, &token, &entry.id).await?;
    let meta: CloudSyncMeta = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Corrupt sync metadata on Google Drive: {}", e))?;
    Ok((Some(meta), cfg, client, token, parent_id))
}

pub async fn list_cloud_snapshots(base_data_dir: &Path) -> Result<Vec<CloudSnapshotInfo>, String> {
    let mut cfg = load_config(base_data_dir);
    if cfg.refresh_token.trim().is_empty() && cfg.access_token.trim().is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client(15)?;
    let token = ensure_access_token(base_data_dir, &mut cfg, &client).await?;
    let space = drive_space(&cfg);
    let parent_id = ensure_parent_folder(base_data_dir, &mut cfg, &client, &token).await?;
    let safe_parent = parent_id.replace('\'', "");
    let q = if space == "appDataFolder" {
        "name contains 'wbifms_backup_' and trashed = false".to_string()
    } else {
        format!(
            "name contains 'wbifms_backup_' and '{}' in parents and trashed = false",
            safe_parent
        )
    };
    let shared_flags = if space == "appDataFolder" {
        ""
    } else {
        "&supportsAllDrives=true&includeItemsFromAllDrives=true"
    };
    let url = format!(
        "{}?spaces={}&orderBy=modifiedTime%20desc&pageSize=20&fields=files(id,name,modifiedTime,size)&q={}{}",
        DRIVE_FILES_API,
        space,
        urlencode(&q),
        shared_flags
    );
    let resp = client
        .get(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| format!("Network error listing Drive backups: {}", e))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Failed listing Drive backups: {}", body));
    }
    let list: DriveFileList = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list
        .files
        .into_iter()
        .map(|f| CloudSnapshotInfo {
            encrypted: f.name.ends_with(".wbenc"),
            file_id: f.id,
            name: f.name,
            modified_time: f.modified_time,
            size_bytes: f.size.and_then(|s| s.parse().ok()).unwrap_or(0),
        })
        .collect())
}

pub async fn upload_backup(
    base_data_dir: &Path,
    db_bytes: &[u8],
    db_path: &Path,
    password: Option<&str>,
) -> Result<BackupUploadResponse, String> {
    let mut cfg = load_config(base_data_dir);
    if normalize_scope(&cfg.scope) == "drive.readonly" {
        return Err("Upload is disabled in Google Drive Read-Only Viewer mode.".into());
    }
    if cfg.refresh_token.trim().is_empty() && cfg.access_token.trim().is_empty() {
        return Err("Google Drive is not connected.".into());
    }
    let (zip_bytes, db_sha256) = build_sync_bundle_bytes(db_bytes, db_path, base_data_dir)?;
    let (payload, encrypted, ext, content_type) = if cfg.encrypt_cloud_backup {
        let pw = password
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Cloud backup encryption is enabled. Please enter your backup password.".to_string())?;
        let enc = crate::encrypted_backup::encrypt_backup(&zip_bytes, pw)?;
        (enc, true, "wbenc", "application/octet-stream")
    } else {
        (zip_bytes, false, "zip", "application/zip")
    };

    let client = http_client(60)?;
    let token = ensure_access_token(base_data_dir, &mut cfg, &client).await?;
    let space = drive_space(&cfg).to_string();
    let parent_id = ensure_parent_folder(base_data_dir, &mut cfg, &client, &token).await?;

    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S");
    let filename = format!("wbifms_backup_{}.{}", stamp, ext);
    let uploaded = upload_drive_file(
        &client,
        &token,
        None,
        &parent_id,
        &filename,
        content_type,
        &payload,
    )
    .await?;

    let meta = CloudSyncMeta {
        version: 1,
        updated_at: chrono::Utc::now().to_rfc3339(),
        device_id: cfg.device_id.clone(),
        file_id: uploaded.id.clone(),
        filename: uploaded.name.clone(),
        sha256: db_sha256.clone(),
        size_bytes: payload.len(),
        encrypted,
    };
    let meta_bytes = serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?;
    let existing_meta = find_file_in_parent(&client, &token, &space, &parent_id, META_FILENAME).await?;
    upload_drive_file(
        &client,
        &token,
        existing_meta.as_ref().map(|e| e.id.as_str()),
        &parent_id,
        META_FILENAME,
        "application/json",
        &meta_bytes,
    )
    .await?;

    // Prune older snapshots beyond keep_snapshots
    let mut pruned_count = 0usize;
    let keep = cfg.keep_snapshots.clamp(1, 20);
    if let Ok(snapshots) = list_cloud_snapshots(base_data_dir).await {
        for old in snapshots.into_iter().skip(keep) {
            let del_url = format!("{}/{}", DRIVE_FILES_API, old.file_id);
            if let Ok(r) = client.delete(&del_url).bearer_auth(&token).send().await {
                if r.status().is_success() {
                    pruned_count += 1;
                }
            }
        }
    }

    cfg.last_synced_sha256 = db_sha256;
    cfg.last_synced_at = meta.updated_at.clone();
    cfg.last_cloud_file_id = meta.file_id.clone();
    save_config(base_data_dir, &cfg)?;

    Ok(BackupUploadResponse {
        message: format!(
            "Backed up {} to Google Drive ({:.1} KB{}).",
            filename,
            payload.len() as f64 / 1024.0,
            if encrypted { ", encrypted" } else { "" }
        ),
        meta,
        pruned_count,
    })
}

pub async fn download_and_unpack_snapshot(
    base_data_dir: &Path,
    file_id: &str,
    encrypted: bool,
    password: Option<&str>,
) -> Result<(Vec<u8>, Vec<(String, Vec<u8>)>, Option<Vec<u8>>), String> {
    let mut cfg = load_config(base_data_dir);
    let client = http_client(60)?;
    let token = ensure_access_token(base_data_dir, &mut cfg, &client).await?;
    let raw = download_drive_file(&client, &token, file_id).await?;
    let zip_bytes = if encrypted || raw.starts_with(b"WBENC") {
        let pw = password
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "This Google Drive backup is encrypted. Please enter your backup password.".to_string())?;
        crate::encrypted_backup::decrypt_backup(&raw, pw)?
    } else {
        raw
    };

    let entries = crate::zip_bundle::extract_zip_archive(&zip_bytes)?;
    let mut found_db: Option<Vec<u8>> = None;
    let mut pdfs: Vec<(String, Vec<u8>)> = Vec::new();
    let mut profiles_json: Option<Vec<u8>> = None;

    for (name, data) in entries {
        if name == "wbifms.db" {
            found_db = Some(data);
        } else if name == "profiles.json" {
            profiles_json = Some(data);
        } else if let Some(fname) = name.strip_prefix("allotment_pdfs/") {
            if !fname.is_empty() && !fname.contains('/') && fname.to_ascii_lowercase().ends_with(".pdf") {
                pdfs.push((fname.to_string(), data));
            }
        }
    }
    let db_bytes = found_db.ok_or_else(|| "Google Drive backup bundle is missing 'wbifms.db'.".to_string())?;
    Ok((db_bytes, pdfs, profiles_json))
}

#[derive(Debug, PartialEq, Eq)]
pub enum SyncDecision {
    UpToDate,
    FetchRemote,
    Conflict,
}

/// 3-way conflict check comparing `local_sha256`, `remote_sha256`, and `last_synced_sha256`.
pub fn decide_sync_action(
    local_sha256: &str,
    remote_sha256: &str,
    last_synced_sha256: &str,
    local_is_empty: bool,
) -> SyncDecision {
    if local_sha256 == remote_sha256 {
        return SyncDecision::UpToDate;
    }
    if local_is_empty {
        return SyncDecision::FetchRemote;
    }
    if !last_synced_sha256.is_empty() && remote_sha256 == last_synced_sha256 {
        // Remote didn't move; only local has new changes.
        return SyncDecision::UpToDate;
    }
    if !last_synced_sha256.is_empty() && local_sha256 == last_synced_sha256 {
        // Local didn't move; remote has newer backup -> safe to auto-fetch!
        return SyncDecision::FetchRemote;
    }
    // Both sides differ from last synced state (or first sync with non-empty local DB).
    SyncDecision::Conflict
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_is_base64url_sha256() {
        let ch = compute_pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk");
        assert_eq!(ch, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn parse_code_from_callback_url_and_raw_code() {
        let (c1, s1) =
            parse_code_and_state("http://127.0.0.1:18475/api/gdrive/oauth/callback?state=abc123&code=4%2Fxyz")
                .unwrap();
        assert_eq!(c1, "4/xyz");
        assert_eq!(s1.as_deref(), Some("abc123"));

        let (c2, s2) = parse_code_and_state("4/rawcode").unwrap();
        assert_eq!(c2, "4/rawcode");
        assert_eq!(s2, None);
    }

    #[test]
    fn public_status_redacts_secrets() {
        let cfg = GdriveConfig {
            client_id: "123.apps.googleusercontent.com".into(),
            client_secret: "SUPER_SECRET".into(),
            access_token: "ya29.token".into(),
            refresh_token: "1//refresh".into(),
            ..Default::default()
        };
        let status = public_status(&cfg);
        assert!(status.configured);
        assert!(status.connected);
        assert!(status.has_client_secret);
        let json = serde_json::to_string(&status).unwrap();
        assert!(!json.contains("SUPER_SECRET"));
        assert!(!json.contains("ya29.token"));
        assert!(!json.contains("1//refresh"));
    }

    #[test]
    fn three_way_sync_decision_prevents_silent_overwrite() {
        assert_eq!(decide_sync_action("a", "a", "x", false), SyncDecision::UpToDate);
        assert_eq!(decide_sync_action("empty", "r", "", true), SyncDecision::FetchRemote);
        assert_eq!(decide_sync_action("base", "remote_new", "base", false), SyncDecision::FetchRemote);
        assert_eq!(decide_sync_action("local_new", "base", "base", false), SyncDecision::UpToDate);
        assert_eq!(decide_sync_action("local_new", "remote_new", "base", false), SyncDecision::Conflict);
        assert_eq!(decide_sync_action("local_data", "remote_data", "", false), SyncDecision::Conflict);
    }

    #[test]
    fn readonly_scope_and_folder_id_extraction() {
        assert_eq!(normalize_scope("drive.readonly"), "drive.readonly");
        assert_eq!(normalize_scope("DRIVE.FILE"), "drive.file");
        assert_eq!(normalize_scope("unknown"), "drive.appdata");
        assert_eq!(
            extract_folder_id("https://drive.google.com/drive/folders/1AbC_dEf-12345?usp=sharing"),
            "1AbC_dEf-12345"
        );
        assert_eq!(
            extract_folder_id("https://drive.google.com/open?id=1XYZ98765&authuser=0"),
            "1XYZ98765"
        );
        assert_eq!(extract_folder_id("  1RAWID001  "), "1RAWID001");
    }
}
