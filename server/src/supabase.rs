//! Supabase REST & Auth client for centralized WBIFMS login, RBAC (F1–F10),
//! user management, and shared Google Drive OAuth config — with zero Edge Functions
//! and full offline fallback to local SQLite (`wbifms.db`).
//!
//! Only the public Publishable / `anon` key is embedded here. Every table is guarded
//! by Row Level Security (RLS) and `SECURITY DEFINER` RPC checks inside `supabase/schema.sql`.
//! Never store a `service_role` key or Google `client_secret` in source code.

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DEFAULT_SUPABASE_URL: &str = "https://xngyhavkevijghtqucru.supabase.co";
pub const DEFAULT_SUPABASE_PUBLISHABLE_KEY: &str =
    "sb_publishable_ELEMxAW0jy3vYsOr4Qs1ww_T7RRBFIO";

const CONFIG_FILENAME: &str = "supabase_config.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SupabaseConfig {
    pub url: String,
    pub publishable_key: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub last_user_id: String,
    pub last_email: String,
}

impl Default for SupabaseConfig {
    fn default() -> Self {
        Self {
            url: DEFAULT_SUPABASE_URL.to_string(),
            publishable_key: DEFAULT_SUPABASE_PUBLISHABLE_KEY.to_string(),
            access_token: String::new(),
            refresh_token: String::new(),
            expires_at: 0,
            last_user_id: String::new(),
            last_email: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteUser {
    pub user_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub email: String,
    pub role: String,
    #[serde(default)]
    pub allowed_modules: Vec<String>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteDriveConfig {
    #[serde(default)]
    pub google_client_id: String,
    #[serde(default)]
    pub google_client_secret: String,
    #[serde(default)]
    pub drive_folder_id: String,
    #[serde(default)]
    pub encrypt_cloud_backup: bool,
}

#[derive(Debug, Clone)]
pub enum SupabaseError {
    Network(String),
    Api(String),
}

impl SupabaseError {
    pub fn message(&self) -> &str {
        match self {
            Self::Network(s) | Self::Api(s) => s,
        }
    }

    pub fn is_network(&self) -> bool {
        matches!(self, Self::Network(_))
    }
}

impl std::fmt::Display for SupabaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message())
    }
}

fn default_true() -> bool {
    true
}

pub fn is_enabled() -> bool {
    if cfg!(test) {
        return false;
    }
    if let Ok(v) = std::env::var("WBIFMS_DISABLE_SUPABASE") {
        if matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes") {
            return false;
        }
    }
    true
}

fn config_path(base_data_dir: &Path) -> PathBuf {
    base_data_dir.join(CONFIG_FILENAME)
}

pub fn load_config(base_data_dir: &Path) -> SupabaseConfig {
    let mut cfg: SupabaseConfig = fs::read_to_string(config_path(base_data_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Ok(env_url) = std::env::var("WBIFMS_SUPABASE_URL") {
        if !env_url.trim().is_empty() {
            cfg.url = env_url.trim().trim_end_matches('/').to_string();
        }
    }
    if let Ok(env_key) = std::env::var("WBIFMS_SUPABASE_PUBLISHABLE_KEY") {
        if !env_key.trim().is_empty() {
            cfg.publishable_key = env_key.trim().to_string();
        }
    }
    if cfg.url.trim().is_empty() {
        cfg.url = DEFAULT_SUPABASE_URL.to_string();
    }
    if cfg.publishable_key.trim().is_empty() {
        cfg.publishable_key = DEFAULT_SUPABASE_PUBLISHABLE_KEY.to_string();
    }
    cfg.url = cfg.url.trim().trim_end_matches('/').to_string();
    cfg
}

pub fn save_config(base_data_dir: &Path, cfg: &SupabaseConfig) -> Result<(), String> {
    if let Some(parent) = config_path(base_data_dir).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let json_text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(config_path(base_data_dir), json_text)
        .map_err(|e| format!("Failed saving supabase config: {}", e))
}

pub fn clear_session(base_data_dir: &Path) {
    let mut cfg = load_config(base_data_dir);
    cfg.access_token.clear();
    cfg.refresh_token.clear();
    cfg.expires_at = 0;
    let _ = save_config(base_data_dir, &cfg);
}

fn http_client() -> Result<Client, SupabaseError> {
    Client::builder()
        .timeout(Duration::from_secs(7))
        .build()
        .map_err(|e| SupabaseError::Network(format!("HTTP client error: {}", e)))
}

fn extract_error_message(body_text: &str, status: reqwest::StatusCode) -> String {
    if body_text.contains("PGRST202") || body_text.contains("Could not find the function public.wbifms_") {
        return "Supabase database functions are not installed yet. Paste and run supabase/schema.sql in your Supabase SQL Editor.".to_string();
    }
    if let Ok(v) = serde_json::from_str::<Value>(body_text) {
        for key in ["msg", "error_description", "message", "error"] {
            if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
                if !s.trim().is_empty() {
                    return s.trim().to_string();
                }
            }
        }
    }
    let trimmed = body_text.trim();
    if trimmed.is_empty() {
        format!("Supabase request failed ({})", status)
    } else {
        format!("Supabase error ({}): {}", status.as_u16(), trimmed)
    }
}

fn normalize_auth_email(user_id: &str, email: &str) -> String {
    let e = email.trim().to_ascii_lowercase();
    if !e.is_empty() {
        e
    } else {
        let slug: String = user_id
            .trim()
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        format!("{}@wbifms.example", slug)
    }
}

fn parse_remote_user(val: Value) -> Result<RemoteUser, SupabaseError> {
    let user_id = val
        .get("user_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if user_id.is_empty() {
        return Err(SupabaseError::Api("Invalid user profile returned from Supabase.".into()));
    }
    let display_name = val
        .get("display_name")
        .and_then(|v| v.as_str())
        .unwrap_or(&user_id)
        .to_string();
    let email = val
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let role = val
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("viewer")
        .to_string();
    let allowed_modules: Vec<String> = val
        .get("allowed_modules")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_else(|| crate::auth::default_modules_for_role(&role));
    let active = val.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
    let created_at = val
        .get("created_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let updated_at = val
        .get("updated_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    Ok(RemoteUser {
        user_id,
        display_name,
        email,
        role,
        allowed_modules,
        active,
        created_at,
        updated_at,
    })
}

async fn call_rpc(
    cfg: &SupabaseConfig,
    rpc_name: &str,
    bearer: Option<&str>,
    body: Value,
) -> Result<Value, SupabaseError> {
    let client = http_client()?;
    let url = format!("{}/rest/v1/rpc/{}", cfg.url, rpc_name);
    let mut req = client
        .post(&url)
        .header("apikey", &cfg.publishable_key)
        .header("Content-Type", "application/json")
        .json(&body);
    if let Some(tok) = bearer.filter(|t| !t.trim().is_empty()) {
        req = req.header("Authorization", format!("Bearer {}", tok));
    }
    let resp = req
        .send()
        .await
        .map_err(|e| SupabaseError::Network(format!("Supabase unreachable: {}", e)))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| SupabaseError::Network(format!("Failed reading Supabase response: {}", e)))?;
    if !status.is_success() {
        return Err(SupabaseError::Api(extract_error_message(&text, status)));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text)
        .map_err(|e| SupabaseError::Api(format!("Invalid JSON from Supabase RPC {}: {}", rpc_name, e)))
}

async fn auth_signup(
    cfg: &SupabaseConfig,
    email: &str,
    password: &str,
) -> Result<(String, Option<(String, String, i64)>), SupabaseError> {
    let client = http_client()?;
    let url = format!("{}/auth/v1/signup", cfg.url);
    let resp = client
        .post(&url)
        .header("apikey", &cfg.publishable_key)
        .header("Content-Type", "application/json")
        .json(&json!({ "email": email, "password": password }))
        .send()
        .await
        .map_err(|e| SupabaseError::Network(format!("Supabase auth unreachable: {}", e)))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| SupabaseError::Network(format!("Failed reading signup response: {}", e)))?;
    if !status.is_success() {
        return Err(SupabaseError::Api(extract_error_message(&text, status)));
    }
    let val: Value = serde_json::from_str(&text)
        .map_err(|e| SupabaseError::Api(format!("Invalid signup JSON: {}", e)))?;

    let user_obj = val.get("user").unwrap_or(&val);
    if let Some(identities) = user_obj.get("identities").and_then(|v| v.as_array()) {
        if identities.is_empty() {
            return Err(SupabaseError::Api(
                "This Email ID is already registered in Supabase Auth. Use a different email or delete the old entry in Supabase Authentication -> Users.".into(),
            ));
        }
    }

    let uid = user_obj
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if uid.is_empty() {
        return Err(SupabaseError::Api("Supabase signup did not return a user ID.".into()));
    }
    let session = match (
        val.get("access_token").and_then(|v| v.as_str()),
        val.get("refresh_token").and_then(|v| v.as_str()),
    ) {
        (Some(at), Some(rt)) => {
            let expires_in = val.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
            Some((
                at.to_string(),
                rt.to_string(),
                chrono::Utc::now().timestamp() + expires_in,
            ))
        }
        _ => None,
    };
    Ok((uid, session))
}

async fn auth_password_grant(
    cfg: &SupabaseConfig,
    email: &str,
    password: &str,
) -> Result<(String, String, i64), SupabaseError> {
    let client = http_client()?;
    let url = format!("{}/auth/v1/token?grant_type=password", cfg.url);
    let resp = client
        .post(&url)
        .header("apikey", &cfg.publishable_key)
        .header("Content-Type", "application/json")
        .json(&json!({ "email": email, "password": password }))
        .send()
        .await
        .map_err(|e| SupabaseError::Network(format!("Supabase auth unreachable: {}", e)))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| SupabaseError::Network(format!("Failed reading login response: {}", e)))?;
    if !status.is_success() {
        let msg = extract_error_message(&text, status);
        if msg.to_ascii_lowercase().contains("invalid login credentials") {
            return Err(SupabaseError::Api("Invalid User ID/Email or password.".into()));
        }
        return Err(SupabaseError::Api(msg));
    }
    let val: Value = serde_json::from_str(&text)
        .map_err(|e| SupabaseError::Api(format!("Invalid login JSON: {}", e)))?;
    let at = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| SupabaseError::Api("Missing access token in Supabase response.".into()))?
        .to_string();
    let rt = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let expires_in = val.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
    Ok((at, rt, chrono::Utc::now().timestamp() + expires_in))
}

async fn ensure_access_token(base_data_dir: &Path) -> Result<(SupabaseConfig, String), SupabaseError> {
    let mut cfg = load_config(base_data_dir);
    let now = chrono::Utc::now().timestamp();
    if !cfg.access_token.is_empty() && cfg.expires_at > now + 60 {
        let tok = cfg.access_token.clone();
        return Ok((cfg, tok));
    }
    if cfg.refresh_token.is_empty() {
        return Err(SupabaseError::Api(
            "Your cloud session expired. Please sign out and sign in again.".into(),
        ));
    }
    let client = http_client()?;
    let url = format!("{}/auth/v1/token?grant_type=refresh_token", cfg.url);
    let resp = client
        .post(&url)
        .header("apikey", &cfg.publishable_key)
        .header("Content-Type", "application/json")
        .json(&json!({ "refresh_token": cfg.refresh_token }))
        .send()
        .await
        .map_err(|e| SupabaseError::Network(format!("Supabase refresh unreachable: {}", e)))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| SupabaseError::Network(format!("Failed reading refresh response: {}", e)))?;
    if !status.is_success() {
        return Err(SupabaseError::Api(
            "Your cloud session expired. Please sign out and sign in again.".into(),
        ));
    }
    let val: Value = serde_json::from_str(&text)
        .map_err(|e| SupabaseError::Api(format!("Invalid refresh JSON: {}", e)))?;
    let at = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| SupabaseError::Api("Missing access token after refresh.".into()))?
        .to_string();
    let rt = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or(&cfg.refresh_token)
        .to_string();
    let expires_in = val.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
    cfg.access_token = at.clone();
    cfg.refresh_token = rt;
    cfg.expires_at = now + expires_in;
    let _ = save_config(base_data_dir, &cfg);
    Ok((cfg, at))
}

pub async fn needs_setup(base_data_dir: &Path) -> Result<bool, SupabaseError> {
    let cfg = load_config(base_data_dir);
    let val = call_rpc(&cfg, "wbifms_needs_setup", None, json!({})).await?;
    Ok(val.as_bool().unwrap_or(true))
}

pub async fn resolve_login_email(
    base_data_dir: &Path,
    identifier: &str,
) -> Result<Option<String>, SupabaseError> {
    let trimmed = identifier.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.contains('@') {
        return Ok(Some(trimmed.to_ascii_lowercase()));
    }
    let cfg = load_config(base_data_dir);
    let val = call_rpc(
        &cfg,
        "wbifms_resolve_login_email",
        None,
        json!({ "p_identifier": trimmed }),
    )
    .await?;
    Ok(val.as_str().map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()))
}

pub async fn setup_initial_admin(
    base_data_dir: &Path,
    user_id: &str,
    display_name: &str,
    email: &str,
    password: &str,
) -> Result<RemoteUser, SupabaseError> {
    let mut cfg = load_config(base_data_dir);
    let auth_email = normalize_auth_email(user_id, email);
    let (_, session_opt) = auth_signup(&cfg, &auth_email, password).await?;

    let (access_token, refresh_token, expires_at) = match session_opt {
        Some(s) => s,
        None => auth_password_grant(&cfg, &auth_email, password).await?,
    };

    cfg.access_token = access_token.clone();
    cfg.refresh_token = refresh_token;
    cfg.expires_at = expires_at;
    cfg.last_user_id = user_id.trim().to_string();
    cfg.last_email = auth_email.clone();
    let _ = save_config(base_data_dir, &cfg);

    let val = call_rpc(
        &cfg,
        "wbifms_bootstrap_admin",
        Some(&access_token),
        json!({
            "p_user_id": user_id.trim(),
            "p_display_name": display_name.trim(),
            "p_email": auth_email,
        }),
    )
    .await?;
    parse_remote_user(val)
}

pub async fn sign_in(
    base_data_dir: &Path,
    identifier: &str,
    password: &str,
) -> Result<(RemoteUser, Option<RemoteDriveConfig>), SupabaseError> {
    let mut cfg = load_config(base_data_dir);
    let email = resolve_login_email(base_data_dir, identifier)
        .await?
        .ok_or_else(|| SupabaseError::Api("Invalid User ID/Email or password.".into()))?;
    let (at, rt, expires_at) = auth_password_grant(&cfg, &email, password).await?;

    let profile_val = call_rpc(&cfg, "wbifms_get_my_profile", Some(&at), json!({})).await?;
    let user = parse_remote_user(profile_val)?;

    cfg.access_token = at.clone();
    cfg.refresh_token = rt;
    cfg.expires_at = expires_at;
    cfg.last_user_id = user.user_id.clone();
    cfg.last_email = user.email.clone();
    let _ = save_config(base_data_dir, &cfg);

    let drive_cfg = call_rpc(&cfg, "wbifms_get_drive_config", Some(&at), json!({}))
        .await
        .ok()
        .and_then(|v| serde_json::from_value::<RemoteDriveConfig>(v).ok());

    Ok((user, drive_cfg))
}

pub async fn get_drive_config(base_data_dir: &Path) -> Result<RemoteDriveConfig, SupabaseError> {
    let (cfg, at) = ensure_access_token(base_data_dir).await?;
    let val = call_rpc(&cfg, "wbifms_get_drive_config", Some(&at), json!({})).await?;
    serde_json::from_value::<RemoteDriveConfig>(val)
        .map_err(|e| SupabaseError::Api(format!("Invalid Drive config from Supabase: {}", e)))
}

pub async fn set_drive_config(
    base_data_dir: &Path,
    client_id: &str,
    client_secret: Option<&str>,
    drive_folder_id: Option<&str>,
    encrypt_cloud_backup: bool,
) -> Result<(), SupabaseError> {
    let (cfg, at) = ensure_access_token(base_data_dir).await?;
    let cleaned_folder = drive_folder_id.map(crate::gdrive::extract_folder_id);
    let _ = call_rpc(
        &cfg,
        "wbifms_admin_set_drive_config",
        Some(&at),
        json!({
            "p_client_id": client_id.trim(),
            "p_client_secret": client_secret.map(|s| s.trim()),
            "p_drive_folder_id": cleaned_folder,
            "p_encrypt_cloud_backup": encrypt_cloud_backup,
        }),
    )
    .await?;
    Ok(())
}

pub async fn list_users(base_data_dir: &Path) -> Result<Vec<RemoteUser>, SupabaseError> {
    let (cfg, at) = ensure_access_token(base_data_dir).await?;
    let val = call_rpc(&cfg, "wbifms_admin_list_users", Some(&at), json!({})).await?;
    let arr = val.as_array().cloned().unwrap_or_default();
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Ok(u) = parse_remote_user(item) {
            out.push(u);
        }
    }
    Ok(out)
}

pub async fn create_user(
    base_data_dir: &Path,
    user_id: &str,
    display_name: &str,
    email: &str,
    password: &str,
    role: &str,
    allowed_modules: &[String],
) -> Result<RemoteUser, SupabaseError> {
    let (cfg, admin_at) = ensure_access_token(base_data_dir).await?;
    let auth_email = normalize_auth_email(user_id, email);
    // Create the auth.users entry WITHOUT modifying Admin's saved session tokens!
    let (new_auth_uid, _discarded_session) = auth_signup(&cfg, &auth_email, password).await?;

    let val = call_rpc(
        &cfg,
        "wbifms_admin_upsert_user",
        Some(&admin_at),
        json!({
            "p_user_id": user_id.trim(),
            "p_auth_user_id": new_auth_uid,
            "p_display_name": display_name.trim(),
            "p_email": auth_email,
            "p_role": role.trim().to_ascii_lowercase(),
            "p_allowed_modules": allowed_modules,
            "p_active": true,
        }),
    )
    .await?;
    parse_remote_user(val)
}

pub async fn update_user(
    base_data_dir: &Path,
    target_user_id: &str,
    display_name: Option<&str>,
    email: Option<&str>,
    role: Option<&str>,
    allowed_modules: Option<&[String]>,
    active: Option<bool>,
) -> Result<RemoteUser, SupabaseError> {
    let (cfg, admin_at) = ensure_access_token(base_data_dir).await?;
    let val = call_rpc(
        &cfg,
        "wbifms_admin_upsert_user",
        Some(&admin_at),
        json!({
            "p_user_id": target_user_id.trim(),
            "p_auth_user_id": Value::Null,
            "p_display_name": display_name,
            "p_email": email.map(|e| e.trim().to_ascii_lowercase()),
            "p_role": role.map(|r| r.trim().to_ascii_lowercase()),
            "p_allowed_modules": allowed_modules,
            "p_active": active,
        }),
    )
    .await?;
    parse_remote_user(val)
}

pub async fn change_password(
    base_data_dir: &Path,
    target_user_id: &str,
    new_password: &str,
) -> Result<(), SupabaseError> {
    let (cfg, admin_at) = ensure_access_token(base_data_dir).await?;
    let _ = call_rpc(
        &cfg,
        "wbifms_admin_change_password",
        Some(&admin_at),
        json!({
            "p_user_id": target_user_id.trim(),
            "p_new_password": new_password,
        }),
    )
    .await?;
    Ok(())
}

pub async fn delete_user(
    base_data_dir: &Path,
    target_user_id: &str,
) -> Result<(), SupabaseError> {
    let (cfg, admin_at) = ensure_access_token(base_data_dir).await?;
    let _ = call_rpc(
        &cfg,
        "wbifms_admin_delete_user",
        Some(&admin_at),
        json!({
            "p_user_id": target_user_id.trim(),
        }),
    )
    .await?;
    Ok(())
}

/// Applies centralized Google Drive OAuth credentials fetched from Supabase into local
/// `gdrive_config.json`, strictly locking Viewers to `drive.readonly` + no auto-upload.
pub fn apply_remote_drive_config(
    base_data_dir: &Path,
    role: &str,
    remote: &RemoteDriveConfig,
) {
    let mut cfg = crate::gdrive::load_config(base_data_dir);
    let mut changed = false;

    let cid = remote.google_client_id.trim();
    if !cid.is_empty() && cfg.client_id.trim() != cid {
        cfg.client_id = cid.to_string();
        cfg.access_token.clear();
        cfg.refresh_token.clear();
        cfg.token_expires_at = 0;
        changed = true;
    }
    let csec = remote.google_client_secret.trim();
    if !csec.is_empty() && cfg.client_secret.trim() != csec {
        cfg.client_secret = csec.to_string();
        changed = true;
    }
    let folder = crate::gdrive::extract_folder_id(&remote.drive_folder_id);
    if !folder.is_empty() && cfg.shared_folder_id.trim() != folder {
        cfg.shared_folder_id = folder.clone();
        changed = true;
    }
    if role == "viewer" {
        if cfg.scope != "drive.readonly" {
            cfg.scope = "drive.readonly".to_string();
            cfg.access_token.clear();
            cfg.refresh_token.clear();
            cfg.token_expires_at = 0;
            changed = true;
        }
        if cfg.auto_backup_on_change {
            cfg.auto_backup_on_change = false;
            changed = true;
        }
    } else if !folder.is_empty() && cfg.scope != "drive.file" {
        cfg.scope = "drive.file".to_string();
        changed = true;
    }
    if cfg.encrypt_cloud_backup != remote.encrypt_cloud_backup {
        cfg.encrypt_cloud_backup = remote.encrypt_cloud_backup;
        changed = true;
    }
    if changed {
        let _ = crate::gdrive::save_config(base_data_dir, &cfg);
    }
}
