//! Offline-first User ID / Password authentication, RBAC (`admin`, `operator`, `viewer`),
//! and granular F1–F10 module access control stored inside `wbifms.db` so accounts sync
//! across Windows, Linux, Browser, and Android via Google Drive backups.

use crate::encrypted_backup::pbkdf2_block;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

pub const SESSION_COOKIE_NAME: &str = "wbifms_session";
const PBKDF2_ROUNDS_USER: u32 = 100_000;
const SESSION_TTL_SECS: i64 = 7 * 24 * 60 * 60; // 7 days

/// Exact F1–F10 module codes matching Sidebar.tsx & App.tsx keyboard shortcuts.
pub const ALL_MODULES: &[&str] = &[
    "F1", // overview     — Dashboard
    "F2", // dashboard    — Closing Balance
    "F3", // allotments   — Allotment Importer
    "F4", // bill-entry   — New Bill Entry (off by default for viewer; Admin can override)
    "F5", // bills        — Bills Register (off by default for viewer; Admin can override)
    "F6", // reports      — Reports Center
    "F7", // hoa-master   — HOA Master (off by default for viewer; Admin can override)
    "F8", // eb02-scanner — EB-02 Bill Scanner (off by default for viewer; Admin can override)
    "F9", // settings     — Settings & Backup (viewer gets Drive Read-Only + Account only)
    "F10", // vendors     — Vendors Directory (off by default for viewer; Admin can override)
];

/// Default modules granted when creating a new `viewer` (Admin can grant or revoke any F1–F10).
pub const VIEWER_DEFAULT_MODULES: &[&str] = &["F1", "F2", "F3", "F6", "F9"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub user_id: String,
    pub display_name: String,
    #[serde(default)]
    pub email: String,
    pub role: String,
    /// Modules stored by Admin for this user (F1–F10).
    pub allowed_modules: Vec<String>,
    /// Effective modules (matches Admin-assigned `allowed_modules` for all roles).
    pub effective_modules: Vec<String>,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub gdrive_client_id: String,
    #[serde(default)]
    pub has_gdrive_client_secret: bool,
    #[serde(default)]
    pub gdrive_shared_folder_id: String,
}

impl AuthUser {
    pub fn bootstrap_admin() -> Self {
        let all: Vec<String> = ALL_MODULES.iter().map(|s| s.to_string()).collect();
        Self {
            user_id: "bootstrap".to_string(),
            display_name: "Setup Mode".to_string(),
            email: String::new(),
            role: "admin".to_string(),
            allowed_modules: all.clone(),
            effective_modules: all,
            active: true,
            created_at: String::new(),
            updated_at: String::new(),
            gdrive_client_id: String::new(),
            has_gdrive_client_secret: false,
            gdrive_shared_folder_id: String::new(),
        }
    }

    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }

    pub fn is_viewer(&self) -> bool {
        self.role == "viewer"
    }

    pub fn has_module(&self, code: &str) -> bool {
        let upper = code.trim().to_ascii_uppercase();
        self.effective_modules.iter().any(|m| m == &upper)
    }

    pub fn has_any_module(&self, codes: &[&str]) -> bool {
        codes.iter().any(|c| self.has_module(c))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatusResponse {
    pub needs_setup: bool,
    pub authenticated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<AuthUser>,
    pub user_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetupAdminRequest {
    pub user_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub user_id: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateUserRequest {
    pub user_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub email: Option<String>,
    pub password: String,
    pub role: String,
    #[serde(default)]
    pub allowed_modules: Option<Vec<String>>,
    #[serde(default)]
    pub gdrive_client_id: Option<String>,
    #[serde(default)]
    pub gdrive_client_secret: Option<String>,
    #[serde(default)]
    pub gdrive_shared_folder_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateUserRequest {
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub allowed_modules: Option<Vec<String>>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub gdrive_client_id: Option<String>,
    /// None keeps existing secret; Some("") clears it; Some(val) replaces it.
    #[serde(default)]
    pub gdrive_client_secret: Option<String>,
    #[serde(default)]
    pub gdrive_shared_folder_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChangePasswordRequest {
    pub new_password: String,
}

#[derive(Debug, Clone)]
struct SessionRecord {
    user_id: String,
    expires_at: i64,
}

fn sessions_store() -> &'static Mutex<HashMap<String, SessionRecord>> {
    static STORE: OnceLock<Mutex<HashMap<String, SessionRecord>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn ensure_users_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS users (
            user_id TEXT PRIMARY KEY COLLATE NOCASE,
            display_name TEXT NOT NULL DEFAULT '',
            email TEXT NOT NULL DEFAULT '',
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL CHECK (role IN ('admin', 'operator', 'viewer')),
            allowed_modules TEXT NOT NULL DEFAULT '[\"F1\",\"F2\",\"F3\",\"F4\",\"F5\",\"F6\",\"F7\",\"F8\",\"F9\",\"F10\"]',
            active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            gdrive_client_id TEXT NOT NULL DEFAULT '',
            gdrive_client_secret TEXT NOT NULL DEFAULT '',
            gdrive_shared_folder_id TEXT NOT NULL DEFAULT ''
        );
        ",
    )
    .map_err(|e| format!("Failed creating users table: {}", e))?;

    // Safe migration for databases created on v1.6.0 / v1.6.1 before newer columns existed.
    let mut existing_cols = HashSet::new();
    if let Ok(mut stmt) = conn.prepare("PRAGMA table_info(users)") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
            for col in rows.flatten() {
                existing_cols.insert(col);
            }
        }
    }
    for (col, ddl) in [
        ("email", "ALTER TABLE users ADD COLUMN email TEXT NOT NULL DEFAULT ''"),
        ("gdrive_client_id", "ALTER TABLE users ADD COLUMN gdrive_client_id TEXT NOT NULL DEFAULT ''"),
        ("gdrive_client_secret", "ALTER TABLE users ADD COLUMN gdrive_client_secret TEXT NOT NULL DEFAULT ''"),
        ("gdrive_shared_folder_id", "ALTER TABLE users ADD COLUMN gdrive_shared_folder_id TEXT NOT NULL DEFAULT ''"),
    ] {
        if !existing_cols.contains(col) {
            let _ = conn.execute(ddl, []);
        }
    }
    Ok(())
}

pub fn sanitize_email(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > 120 {
        return Err("Email ID is too long.".into());
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err("Please enter a valid Email ID (e.g., name@gmail.com).".into());
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || trimmed.contains(' ') || domain.contains('@') {
        return Err("Please enter a valid Email ID (e.g., name@gmail.com).".into());
    }
    Ok(trimmed)
}

pub fn normalize_role(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "admin" => Ok("admin"),
        "operator" => Ok("operator"),
        "viewer" => Ok("viewer"),
        other => Err(format!(
            "Invalid role '{}'. Allowed roles: admin, operator, viewer.",
            other
        )),
    }
}

pub fn sanitize_user_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.len() < 3 || trimmed.len() > 48 {
        return Err("User ID must be between 3 and 48 characters.".into());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err("User ID can only contain letters, numbers, '.', '_', and '-'.".into());
    }
    Ok(trimmed.to_string())
}

pub fn sanitize_modules(raw: &[String]) -> Vec<String> {
    let allowed: HashSet<&str> = ALL_MODULES.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in raw {
        let code = item.trim().to_ascii_uppercase();
        if allowed.contains(code.as_str()) && seen.insert(code.clone()) {
            out.push(code);
        }
    }
    // Preserve canonical F1..F10 order
    out.sort_by_key(|m| ALL_MODULES.iter().position(|x| *x == m.as_str()).unwrap_or(99));
    out
}

pub fn default_modules_for_role(role: &str) -> Vec<String> {
    if role == "viewer" {
        VIEWER_DEFAULT_MODULES.iter().map(|s| s.to_string()).collect()
    } else {
        ALL_MODULES.iter().map(|s| s.to_string()).collect()
    }
}

/// Returns the sanitized F1–F10 module list exactly as granted by the Admin
/// (defaults restrict Viewers to F1/F2/F3/F6/F9, but Admin can override any module).
pub fn compute_effective_modules(_role: &str, allowed_modules: &[String]) -> Vec<String> {
    sanitize_modules(allowed_modules)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn hash_password(password: &str) -> Result<String, String> {
    if password.chars().count() < 6 {
        return Err("Password must be at least 6 characters long.".into());
    }
    let mut salt = [0u8; 16];
    getrandom::getrandom(&mut salt)
        .map_err(|e| format!("Failed generating random salt: {}", e))?;
    let dk = pbkdf2_block(password.as_bytes(), &salt, PBKDF2_ROUNDS_USER, 1);
    Ok(format!(
        "pbkdf2-sha256${}${}${}",
        PBKDF2_ROUNDS_USER,
        STANDARD.encode(salt),
        STANDARD.encode(dk)
    ))
}

pub fn verify_password(password: &str, encoded: &str) -> bool {
    let parts: Vec<&str> = encoded.split('$').collect();
    if parts.len() != 4 || parts[0] != "pbkdf2-sha256" {
        return false;
    }
    let Ok(rounds) = parts[1].parse::<u32>() else {
        return false;
    };
    if rounds < 1_000 || rounds > 2_000_000 {
        return false;
    }
    let Ok(salt) = STANDARD.decode(parts[2]) else {
        return false;
    };
    let Ok(expected) = STANDARD.decode(parts[3]) else {
        return false;
    };
    let computed = pbkdf2_block(password.as_bytes(), &salt, rounds, 1);
    ct_eq(&computed, &expected)
}

fn row_to_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<AuthUser> {
    let user_id: String = row.get(0)?;
    let display_name: String = row.get(1)?;
    let email: String = row.get(2).unwrap_or_default();
    let role: String = row.get(3)?;
    let mods_json: String = row.get(4)?;
    let active_i: i64 = row.get(5)?;
    let created_at: String = row.get(6)?;
    let updated_at: String = row.get(7)?;
    let gdrive_client_id: String = row.get(8).unwrap_or_default();
    let gdrive_client_secret: String = row.get(9).unwrap_or_default();
    let gdrive_shared_folder_id: String = row.get(10).unwrap_or_default();
    let parsed_mods: Vec<String> = serde_json::from_str(&mods_json).unwrap_or_else(|_| {
        default_modules_for_role(&role)
    });
    let allowed_modules = sanitize_modules(&parsed_mods);
    let effective_modules = compute_effective_modules(&role, &allowed_modules);
    Ok(AuthUser {
        user_id,
        display_name,
        email,
        role,
        allowed_modules,
        effective_modules,
        active: active_i != 0,
        created_at,
        updated_at,
        gdrive_client_id,
        has_gdrive_client_secret: !gdrive_client_secret.trim().is_empty(),
        gdrive_shared_folder_id,
    })
}

pub fn get_user_gdrive_seed(
    conn: &Connection,
    user_id: &str,
) -> Option<(String, String, String)> {
    conn.query_row(
        "SELECT gdrive_client_id, gdrive_client_secret, gdrive_shared_folder_id
         FROM users WHERE user_id = ?1",
        params![user_id.trim()],
        |r| {
            Ok((
                r.get::<_, String>(0).unwrap_or_default(),
                r.get::<_, String>(1).unwrap_or_default(),
                r.get::<_, String>(2).unwrap_or_default(),
            ))
        },
    )
    .optional()
    .ok()
    .flatten()
}

/// Applies optional OAuth credentials stored on the user row into local `gdrive_config.json`
/// so users don't have to manually type Client ID / Secret / Shared Folder ID on every device.
pub fn apply_user_gdrive_seed(
    base_data_dir: &std::path::Path,
    role: &str,
    seed: &(String, String, String),
) {
    let cid = seed.0.trim();
    let csec = seed.1.trim();
    let shared = crate::gdrive::extract_folder_id(&seed.2);
    if cid.is_empty() && csec.is_empty() && shared.is_empty() {
        return;
    }
    let mut cfg = crate::gdrive::load_config(base_data_dir);
    let mut changed = false;

    if !cid.is_empty() && cfg.client_id.trim() != cid {
        cfg.client_id = cid.to_string();
        cfg.access_token.clear();
        cfg.refresh_token.clear();
        cfg.token_expires_at = 0;
        changed = true;
    }
    if !csec.is_empty() && cfg.client_secret.trim() != csec {
        cfg.client_secret = csec.to_string();
        changed = true;
    }
    if !shared.is_empty() && cfg.shared_folder_id.trim() != shared {
        cfg.shared_folder_id = shared;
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
    }
    if changed {
        let _ = crate::gdrive::save_config(base_data_dir, &cfg);
    }
}

/// Caches a Supabase-verified user profile (and optionally their password hash) in local
/// `wbifms.db` so the app keeps working seamlessly when offline.
pub fn upsert_cached_user_from_remote(
    conn: &Connection,
    remote: &crate::supabase::RemoteUser,
    password_plain: Option<&str>,
) -> Result<AuthUser, String> {
    let role = normalize_role(&remote.role)?.to_string();
    let mods = compute_effective_modules(&role, &remote.allowed_modules);
    let mods_json = serde_json::to_string(&mods).map_err(|e| e.to_string())?;
    let active_i = if remote.active { 1 } else { 0 };
    let display_name = if remote.display_name.trim().is_empty() {
        remote.user_id.trim().to_string()
    } else {
        remote.display_name.trim().to_string()
    };
    let email = remote.email.trim().to_ascii_lowercase();

    let exists: Option<String> = conn
        .query_row(
            "SELECT user_id FROM users WHERE LOWER(user_id) = LOWER(?1) LIMIT 1",
            params![remote.user_id.trim()],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed checking cached user: {}", e))?;

    if let Some(existing_id) = exists {
        if let Some(pw) = password_plain.filter(|p| !p.is_empty()) {
            let hash = hash_password(pw)?;
            conn.execute(
                "UPDATE users
                 SET display_name = ?1, email = ?2, password_hash = ?3, role = ?4,
                     allowed_modules = ?5, active = ?6, updated_at = datetime('now', 'localtime')
                 WHERE user_id = ?7",
                params![display_name, email, hash, role, mods_json, active_i, existing_id],
            )
            .map_err(|e| format!("Failed updating cached user: {}", e))?;
        } else {
            conn.execute(
                "UPDATE users
                 SET display_name = ?1, email = ?2, role = ?3,
                     allowed_modules = ?4, active = ?5, updated_at = datetime('now', 'localtime')
                 WHERE user_id = ?6",
                params![display_name, email, role, mods_json, active_i, existing_id],
            )
            .map_err(|e| format!("Failed updating cached user: {}", e))?;
        }
        get_user(conn, &existing_id)?.ok_or_else(|| "Failed reading cached user.".to_string())
    } else {
        let hash = if let Some(pw) = password_plain.filter(|p| p.chars().count() >= 6) {
            hash_password(pw)?
        } else {
            // Unusable placeholder hash for synced rows whose password isn't known locally yet
            let mut rnd = [0u8; 24];
            let _ = getrandom::getrandom(&mut rnd);
            format!("supabase-only${}", URL_SAFE_NO_PAD.encode(rnd))
        };
        conn.execute(
            "INSERT INTO users (user_id, display_name, email, password_hash, role, allowed_modules, active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![remote.user_id.trim(), display_name, email, hash, role, mods_json, active_i],
        )
        .map_err(|e| format!("Failed caching remote user: {}", e))?;
        get_user(conn, remote.user_id.trim())?
            .ok_or_else(|| "Failed reading newly cached user.".to_string())
    }
}

pub fn count_users(conn: &Connection) -> Result<usize, String> {
    let c: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
        .map_err(|e| format!("Failed counting users: {}", e))?;
    Ok(c.max(0) as usize)
}

fn count_active_admins(conn: &Connection) -> Result<usize, String> {
    let c: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND active = 1",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Failed counting active admins: {}", e))?;
    Ok(c.max(0) as usize)
}

fn email_in_use(conn: &Connection, email: &str, exclude_user_id: Option<&str>) -> Result<bool, String> {
    let cleaned = email.trim();
    if cleaned.is_empty() {
        return Ok(false);
    }
    let found: Option<String> = match exclude_user_id {
        Some(uid) => conn
            .query_row(
                "SELECT user_id FROM users WHERE email != '' AND LOWER(email) = LOWER(?1) AND LOWER(user_id) != LOWER(?2) LIMIT 1",
                params![cleaned, uid],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed checking email uniqueness: {}", e))?,
        None => conn
            .query_row(
                "SELECT user_id FROM users WHERE email != '' AND LOWER(email) = LOWER(?1) LIMIT 1",
                params![cleaned],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed checking email uniqueness: {}", e))?,
    };
    Ok(found.is_some())
}

pub fn record_auth_audit(conn: &Connection, event_type: &str, entity_key: &str, details: &str) {
    let _ = conn.execute(
        "INSERT INTO audit_events (event_type, entity_key, details) VALUES (?1, ?2, ?3)",
        params![event_type, entity_key, details],
    );
}

pub fn get_user(conn: &Connection, user_id: &str) -> Result<Option<AuthUser>, String> {
    conn.query_row(
        "SELECT user_id, display_name, email, role, allowed_modules, active, created_at, updated_at,
                gdrive_client_id, gdrive_client_secret, gdrive_shared_folder_id
         FROM users WHERE user_id = ?1",
        params![user_id.trim()],
        row_to_user,
    )
    .optional()
    .map_err(|e| format!("Failed loading user: {}", e))
}

pub fn list_users(conn: &Connection) -> Result<Vec<AuthUser>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT user_id, display_name, email, role, allowed_modules, active, created_at, updated_at,
                    gdrive_client_id, gdrive_client_secret, gdrive_shared_folder_id
             FROM users
             ORDER BY CASE role WHEN 'admin' THEN 0 WHEN 'operator' THEN 1 ELSE 2 END, LOWER(user_id) ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_user)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn setup_initial_admin(conn: &Connection, req: &SetupAdminRequest) -> Result<AuthUser, String> {
    if count_users(conn)? > 0 {
        return Err("Initial admin setup has already been completed.".into());
    }
    let user_id = sanitize_user_id(&req.user_id)?;
    let email = sanitize_email(&req.email)?;
    let display_name = if req.display_name.trim().is_empty() {
        user_id.clone()
    } else {
        req.display_name.trim().to_string()
    };
    let hash = hash_password(&req.password)?;
    let all_mods = default_modules_for_role("admin");
    let mods_json = serde_json::to_string(&all_mods).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO users (user_id, display_name, email, password_hash, role, allowed_modules, active)
         VALUES (?1, ?2, ?3, ?4, 'admin', ?5, 1)",
        params![user_id, display_name, email, hash, mods_json],
    )
    .map_err(|e| format!("Failed creating initial admin: {}", e))?;
    record_auth_audit(conn, "AUTH_SETUP", &user_id, "Initial admin account created");
    get_user(conn, &user_id)?
        .ok_or_else(|| "Failed reading newly created admin user.".to_string())
}

pub fn create_user(
    conn: &Connection,
    req: &CreateUserRequest,
    actor_id: &str,
) -> Result<AuthUser, String> {
    let user_id = sanitize_user_id(&req.user_id)?;
    if get_user(conn, &user_id)?.is_some() {
        return Err(format!("User ID '{}' already exists.", user_id));
    }
    let email = sanitize_email(req.email.as_deref().unwrap_or(""))?;
    if email_in_use(conn, &email, None)? {
        return Err(format!("Email ID '{}' is already assigned to another user.", email));
    }
    let role = normalize_role(&req.role)?;
    let display_name = if req.display_name.trim().is_empty() {
        user_id.clone()
    } else {
        req.display_name.trim().to_string()
    };
    let hash = hash_password(&req.password)?;
    let raw_mods = req
        .allowed_modules
        .clone()
        .unwrap_or_else(|| default_modules_for_role(role));
    let mods = compute_effective_modules(role, &raw_mods);
    let mods_json = serde_json::to_string(&mods).map_err(|e| e.to_string())?;
    let gd_cid = req.gdrive_client_id.as_deref().unwrap_or("").trim().to_string();
    let gd_sec = req.gdrive_client_secret.as_deref().unwrap_or("").trim().to_string();
    let gd_folder = crate::gdrive::extract_folder_id(
        req.gdrive_shared_folder_id.as_deref().unwrap_or(""),
    );
    conn.execute(
        "INSERT INTO users (user_id, display_name, email, password_hash, role, allowed_modules, active,
                            gdrive_client_id, gdrive_client_secret, gdrive_shared_folder_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?9)",
        params![user_id, display_name, email, hash, role, mods_json, gd_cid, gd_sec, gd_folder],
    )
    .map_err(|e| format!("Failed creating user: {}", e))?;
    record_auth_audit(
        conn,
        "USER_CREATED",
        &user_id,
        &format!("Created by {} (role={}, modules={})", actor_id, role, mods.join(",")),
    );
    get_user(conn, &user_id)?.ok_or_else(|| "Failed reading newly created user.".to_string())
}

pub fn update_user(
    conn: &Connection,
    target_id: &str,
    req: &UpdateUserRequest,
    actor_id: &str,
) -> Result<AuthUser, String> {
    let existing = get_user(conn, target_id)?
        .ok_or_else(|| format!("User '{}' not found.", target_id))?;
    let existing_seed = get_user_gdrive_seed(conn, &existing.user_id).unwrap_or_default();

    let new_role = match req.role.as_deref() {
        Some(r) => normalize_role(r)?.to_string(),
        None => existing.role.clone(),
    };
    let new_active = req.active.unwrap_or(existing.active);
    let new_display_name = match req.display_name.as_deref() {
        Some(name) if !name.trim().is_empty() => name.trim().to_string(),
        Some(_) => existing.user_id.clone(),
        None => existing.display_name.clone(),
    };
    let new_email = match req.email.as_deref() {
        Some(v) => sanitize_email(v)?,
        None => existing.email.clone(),
    };
    if email_in_use(conn, &new_email, Some(&existing.user_id))? {
        return Err(format!("Email ID '{}' is already assigned to another user.", new_email));
    }
    let raw_mods = req
        .allowed_modules
        .clone()
        .unwrap_or_else(|| existing.allowed_modules.clone());
    let new_mods = compute_effective_modules(&new_role, &raw_mods);
    let new_gd_cid = match req.gdrive_client_id.as_deref() {
        Some(v) => v.trim().to_string(),
        None => existing_seed.0,
    };
    let new_gd_sec = match req.gdrive_client_secret.as_deref() {
        Some(v) => v.trim().to_string(),
        None => existing_seed.1,
    };
    let new_gd_folder = match req.gdrive_shared_folder_id.as_deref() {
        Some(v) => crate::gdrive::extract_folder_id(v),
        None => existing_seed.2,
    };

    // Guard against removing the last active admin or locking out admin settings (F9).
    let was_active_admin = existing.role == "admin" && existing.active;
    let stays_active_admin = new_role == "admin" && new_active;
    if was_active_admin && !stays_active_admin && count_active_admins(conn)? <= 1 {
        return Err("Cannot demote or disable the last active Admin account.".into());
    }
    let mut final_mods = new_mods;
    if stays_active_admin && existing.user_id.eq_ignore_ascii_case(actor_id) && !final_mods.iter().any(|m| m == "F9") {
        final_mods.push("F9".to_string());
        final_mods = sanitize_modules(&final_mods);
    }

    let mods_json = serde_json::to_string(&final_mods).map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE users
         SET display_name = ?1,
             email = ?2,
             role = ?3,
             allowed_modules = ?4,
             active = ?5,
             gdrive_client_id = ?6,
             gdrive_client_secret = ?7,
             gdrive_shared_folder_id = ?8,
             updated_at = datetime('now', 'localtime')
         WHERE user_id = ?9",
        params![
            new_display_name,
            new_email,
            new_role,
            mods_json,
            if new_active { 1 } else { 0 },
            new_gd_cid,
            new_gd_sec,
            new_gd_folder,
            existing.user_id
        ],
    )
    .map_err(|e| format!("Failed updating user: {}", e))?;

    if !new_active {
        invalidate_user_sessions(&existing.user_id);
    }

    record_auth_audit(
        conn,
        "USER_UPDATED",
        &existing.user_id,
        &format!(
            "Updated by {} (role={}, active={}, modules={})",
            actor_id,
            new_role,
            new_active,
            final_mods.join(",")
        ),
    );
    get_user(conn, &existing.user_id)?.ok_or_else(|| "User disappeared after update.".to_string())
}

pub fn change_password(
    conn: &Connection,
    target_id: &str,
    new_password: &str,
    actor_id: &str,
) -> Result<(), String> {
    let existing = get_user(conn, target_id)?
        .ok_or_else(|| format!("User '{}' not found.", target_id))?;
    let hash = hash_password(new_password)?;
    conn.execute(
        "UPDATE users SET password_hash = ?1, updated_at = datetime('now', 'localtime') WHERE user_id = ?2",
        params![hash, existing.user_id],
    )
    .map_err(|e| format!("Failed updating password: {}", e))?;
    invalidate_user_sessions(&existing.user_id);
    record_auth_audit(
        conn,
        "USER_PASSWORD_CHANGED",
        &existing.user_id,
        &format!("Password reset by {}", actor_id),
    );
    Ok(())
}

pub fn delete_user(conn: &Connection, target_id: &str, actor_id: &str) -> Result<(), String> {
    let existing = get_user(conn, target_id)?
        .ok_or_else(|| format!("User '{}' not found.", target_id))?;
    if existing.user_id.eq_ignore_ascii_case(actor_id) {
        return Err("You cannot delete the account you are currently signed in with.".into());
    }
    if existing.role == "admin" && existing.active && count_active_admins(conn)? <= 1 {
        return Err("Cannot delete the last active Admin account.".into());
    }
    conn.execute(
        "DELETE FROM users WHERE user_id = ?1",
        params![existing.user_id],
    )
    .map_err(|e| format!("Failed deleting user: {}", e))?;
    invalidate_user_sessions(&existing.user_id);
    record_auth_audit(
        conn,
        "USER_DELETED",
        &existing.user_id,
        &format!("Deleted by {}", actor_id),
    );
    Ok(())
}

pub fn authenticate(conn: &Connection, identifier: &str, password: &str) -> Result<AuthUser, String> {
    let trimmed = identifier.trim();
    let row: Option<(String, String, bool)> = conn
        .query_row(
            "SELECT user_id, password_hash, active
             FROM users
             WHERE LOWER(user_id) = LOWER(?1) OR (email != '' AND LOWER(email) = LOWER(?1))
             LIMIT 1",
            params![trimmed],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)),
        )
        .optional()
        .map_err(|e| format!("Login lookup failed: {}", e))?;

    let Some((canonical_id, stored_hash, active)) = row else {
        return Err("Invalid User ID/Email or password.".into());
    };
    if !active {
        return Err("This account has been disabled by the administrator.".into());
    }
    if !verify_password(password, &stored_hash) {
        return Err("Invalid User ID/Email or password.".into());
    }
    let user = get_user(conn, &canonical_id)?
        .ok_or_else(|| "Invalid User ID/Email or password.".to_string())?;
    record_auth_audit(conn, "USER_LOGIN", &canonical_id, &format!("Signed in ({})", user.role));
    Ok(user)
}

pub fn create_session(user_id: &str) -> String {
    let mut raw = [0u8; 32];
    if getrandom::getrandom(&mut raw).is_err() {
        let now = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let bytes = now.to_le_bytes();
        for i in 0..32 {
            raw[i] = bytes[i % 8] ^ (i as u8);
        }
    }
    let token = URL_SAFE_NO_PAD.encode(raw);
    let expires_at = chrono::Utc::now().timestamp() + SESSION_TTL_SECS;
    if let Ok(mut map) = sessions_store().lock() {
        // Opportunistic cleanup of expired tokens
        let now = chrono::Utc::now().timestamp();
        map.retain(|_, v| v.expires_at > now);
        map.insert(
            token.clone(),
            SessionRecord {
                user_id: user_id.to_string(),
                expires_at,
            },
        );
    }
    token
}

pub fn resolve_session_user_id(token: &str) -> Option<String> {
    let now = chrono::Utc::now().timestamp();
    let mut map = sessions_store().lock().ok()?;
    if let Some(rec) = map.get(token) {
        if rec.expires_at > now {
            return Some(rec.user_id.clone());
        }
        map.remove(token);
    }
    None
}

pub fn remove_session(token: &str) {
    if let Ok(mut map) = sessions_store().lock() {
        map.remove(token);
    }
}

pub fn invalidate_user_sessions(user_id: &str) {
    if let Ok(mut map) = sessions_store().lock() {
        map.retain(|_, v| !v.user_id.eq_ignore_ascii_case(user_id));
    }
}

pub fn clear_all_sessions() {
    if let Ok(mut map) = sessions_store().lock() {
        map.clear();
    }
}

pub fn extract_cookie_token(cookie_header: Option<&str>) -> Option<String> {
    let raw = cookie_header?;
    for part in raw.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        let k = kv.next()?.trim();
        let v = kv.next()?.trim();
        if k == SESSION_COOKIE_NAME && !v.is_empty() {
            return Some(v.to_string());
        }
    }
    None
}

pub fn build_session_cookie(token: &str) -> String {
    format!(
        "{}={}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
        SESSION_COOKIE_NAME, token, SESSION_TTL_SECS
    )
}

pub fn build_clear_session_cookie() -> String {
    format!(
        "{}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
        SESSION_COOKIE_NAME
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE audit_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                event_type TEXT NOT NULL,
                entity_key TEXT NOT NULL,
                details TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
            );",
        )
        .unwrap();
        ensure_users_schema(&conn).unwrap();
        conn
    }

    #[test]
    fn password_hash_roundtrip_and_rejects_wrong() {
        let h = hash_password("Secret#2027").unwrap();
        assert!(h.starts_with("pbkdf2-sha256$"));
        assert!(verify_password("Secret#2027", &h));
        assert!(!verify_password("Wrong#2027", &h));
    }

    #[test]
    fn setup_roles_viewer_module_restrictions_and_last_admin_guard() {
        let conn = mem_conn();
        assert_eq!(count_users(&conn).unwrap(), 0);

        let admin = setup_initial_admin(
            &conn,
            &SetupAdminRequest {
                user_id: "admin1".into(),
                display_name: "Head Clerk".into(),
                email: "admin@gmail.com".into(),
                password: "password123".into(),
            },
        )
        .unwrap();
        assert_eq!(admin.role, "admin");
        assert_eq!(admin.email, "admin@gmail.com");
        assert_eq!(admin.effective_modules.len(), 10);

        // Setup cannot run twice
        assert!(setup_initial_admin(
            &conn,
            &SetupAdminRequest {
                user_id: "admin2".into(),
                display_name: "Other".into(),
                email: "other@gmail.com".into(),
                password: "password123".into(),
            }
        )
        .is_err());

        // Default viewer (no explicit allowed_modules) restricts F4/F5/F7/F8/F10
        let viewer = create_user(
            &conn,
            &CreateUserRequest {
                user_id: "view1".into(),
                display_name: "Viewer".into(),
                email: Some("Viewer@Gmail.com".into()),
                password: "viewerpass".into(),
                role: "viewer".into(),
                allowed_modules: None,
                gdrive_client_id: Some("123.apps.googleusercontent.com".into()),
                gdrive_client_secret: Some("MY_SECRET".into()),
                gdrive_shared_folder_id: Some("https://drive.google.com/drive/folders/FOLDER99?usp=sharing".into()),
            },
            "admin1",
        )
        .unwrap();
        assert_eq!(viewer.email, "viewer@gmail.com");
        assert_eq!(viewer.effective_modules, vec!["F1", "F2", "F3", "F6", "F9"]);
        assert!(!viewer.has_module("F5"));
        assert_eq!(viewer.gdrive_client_id, "123.apps.googleusercontent.com");
        assert!(viewer.has_gdrive_client_secret);
        assert_eq!(viewer.gdrive_shared_folder_id, "FOLDER99");
        let v_json = serde_json::to_string(&viewer).unwrap();
        assert!(!v_json.contains("MY_SECRET"));

        // Duplicate email must be rejected
        assert!(create_user(
            &conn,
            &CreateUserRequest {
                user_id: "dupemail".into(),
                display_name: "Dup".into(),
                email: Some("viewer@gmail.com".into()),
                password: "password123".into(),
                role: "operator".into(),
                allowed_modules: None,
                gdrive_client_id: None,
                gdrive_client_secret: None,
                gdrive_shared_folder_id: None,
            },
            "admin1",
        )
        .is_err());

        // Admin can explicitly grant F5 (Bill Register) to viewer or revoke F2
        let viewer_granted = update_user(
            &conn,
            "view1",
            &UpdateUserRequest {
                display_name: None,
                email: None,
                role: None,
                allowed_modules: Some(vec!["F1".into(), "F5".into(), "F6".into()]),
                active: None,
                gdrive_client_id: None,
                gdrive_client_secret: None,
                gdrive_shared_folder_id: None,
            },
            "admin1",
        )
        .unwrap();
        assert_eq!(viewer_granted.effective_modules, vec!["F1", "F5", "F6"]);
        assert!(viewer_granted.has_module("F5"));
        assert!(!viewer_granted.has_module("F2"));
        assert!(viewer_granted.has_gdrive_client_secret);

        // Operator can have custom subset of modules
        let op = create_user(
            &conn,
            &CreateUserRequest {
                user_id: "op1".into(),
                display_name: "Operator".into(),
                email: None,
                password: "oppassword".into(),
                role: "operator".into(),
                allowed_modules: Some(vec!["F1".into(), "F4".into(), "F5".into()]),
                gdrive_client_id: None,
                gdrive_client_secret: None,
                gdrive_shared_folder_id: None,
            },
            "admin1",
        )
        .unwrap();
        assert_eq!(op.effective_modules, vec!["F1", "F4", "F5"]);

        // Cannot delete or demote last active admin
        assert!(delete_user(&conn, "admin1", "op1").is_err());
        assert!(update_user(
            &conn,
            "admin1",
            &UpdateUserRequest {
                display_name: None,
                email: None,
                role: Some("operator".into()),
                allowed_modules: None,
                active: None,
                gdrive_client_id: None,
                gdrive_client_secret: None,
                gdrive_shared_folder_id: None,
            },
            "admin1"
        )
        .is_err());

        // Authenticate works case-insensitively by User ID OR Email ID and password change invalidates sessions
        assert!(authenticate(&conn, "VIEW1", "viewerpass").is_ok());
        assert!(authenticate(&conn, "viewer@gmail.com", "viewerpass").is_ok());
        assert!(authenticate(&conn, "VIEWER@GMAIL.COM", "viewerpass").is_ok());
        assert!(authenticate(&conn, "view1", "wrongpass").is_err());
        let tok = create_session("view1");
        assert!(resolve_session_user_id(&tok).is_some());
        change_password(&conn, "view1", "newpass99", "admin1").unwrap();
        assert!(resolve_session_user_id(&tok).is_none());
        assert!(authenticate(&conn, "viewer@gmail.com", "newpass99").is_ok());
    }
}
