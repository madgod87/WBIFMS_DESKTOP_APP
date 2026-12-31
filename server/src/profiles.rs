//! Multi-DDO / Multi-Office profile manager backed by `profiles.json` beside the default `wbifms.db`.
//! Each profile keeps its own isolated SQLite database and `allotment_pdfs/` folder.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfficeProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub ddo_code: String,
    pub db_path: String,
    #[serde(default)]
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfilesRegistry {
    pub active_id: String,
    pub profiles: Vec<OfficeProfile>,
}

fn registry_path(base_dir: &Path) -> PathBuf {
    base_dir.join("profiles.json")
}

pub fn sanitize_profile_id(raw: &str) -> String {
    let s: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = s.trim_matches('_').to_string();
    if trimmed.is_empty() {
        format!("office_{}", chrono::Local::now().timestamp())
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn looks_like_windows_path(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    (bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/'))
        || raw.contains('\\')
}

fn default_path_for_profile(base_dir: &Path, default_db_path: &Path, profile_id: &str) -> PathBuf {
    if profile_id == "default" {
        default_db_path.to_path_buf()
    } else {
        base_dir
            .join("profiles")
            .join(sanitize_profile_id(profile_id))
            .join("wbifms.db")
    }
}

/// Ensures a profile's `db_path` belongs to the current OS and (on Android) stays inside
/// the app sandbox (`base_dir`). Prevents crashes when Google Drive syncs `profiles.json`
/// between Windows, Linux, and Android.
pub fn resolve_safe_db_path(
    raw_db_path: &str,
    base_dir: &Path,
    default_db_path: &Path,
    profile_id: &str,
) -> (PathBuf, bool) {
    let trimmed = raw_db_path.trim();
    if trimmed.is_empty() {
        return (default_path_for_profile(base_dir, default_db_path, profile_id), true);
    }
    #[cfg(not(target_os = "windows"))]
    if looks_like_windows_path(trimmed) {
        return (default_path_for_profile(base_dir, default_db_path, profile_id), true);
    }
    #[cfg(target_os = "windows")]
    if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        return (default_path_for_profile(base_dir, default_db_path, profile_id), true);
    }
    let candidate = PathBuf::from(trimmed);
    if !candidate.is_absolute() {
        return (default_path_for_profile(base_dir, default_db_path, profile_id), true);
    }
    #[cfg(target_os = "android")]
    if !candidate.starts_with(base_dir) {
        return (default_path_for_profile(base_dir, default_db_path, profile_id), true);
    }
    (candidate, false)
}

pub fn load_registry(base_dir: &Path, default_db_path: &Path) -> ProfilesRegistry {
    let path = registry_path(base_dir);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut reg) = serde_json::from_str::<ProfilesRegistry>(&raw) {
            if !reg.profiles.is_empty() {
                let mut healed = false;
                for p in &mut reg.profiles {
                    let (safe_path, changed) =
                        resolve_safe_db_path(&p.db_path, base_dir, default_db_path, &p.id);
                    if changed {
                        p.db_path = safe_path.display().to_string();
                        healed = true;
                    }
                    p.is_active = p.id == reg.active_id;
                }
                if !reg.profiles.iter().any(|p| p.id == reg.active_id) {
                    reg.active_id = reg.profiles[0].id.clone();
                    for p in &mut reg.profiles {
                        p.is_active = p.id == reg.active_id;
                    }
                    healed = true;
                }
                if healed {
                    let _ = save_registry(base_dir, &reg);
                }
                return reg;
            }
        }
    }
    let reg = ProfilesRegistry {
        active_id: "default".into(),
        profiles: vec![OfficeProfile {
            id: "default".into(),
            name: "Primary Office (Default)".into(),
            ddo_code: String::new(),
            db_path: default_db_path.display().to_string(),
            is_active: true,
        }],
    };
    let _ = save_registry(base_dir, &reg);
    reg
}

/// Merges profile metadata (names, DDO codes, IDs) from a synced `profiles.json` while
/// ALWAYS rewriting `db_path` to a safe local path for the current OS.
pub fn merge_remote_profiles_safely(
    base_dir: &Path,
    default_db_path: &Path,
    remote_json: &[u8],
) -> Result<(), String> {
    let remote = serde_json::from_slice::<ProfilesRegistry>(remote_json)
        .map_err(|e| format!("Invalid remote profiles.json: {}", e))?;
    if remote.profiles.is_empty() {
        return Ok(());
    }
    let local = load_registry(base_dir, default_db_path);
    let mut merged = ProfilesRegistry {
        active_id: local.active_id.clone(),
        profiles: local.profiles.clone(),
    };
    for rp in remote.profiles {
        let safe_id = if rp.id.trim().is_empty() {
            "default".to_string()
        } else {
            rp.id.trim().to_string()
        };
        if let Some(existing) = merged.profiles.iter_mut().find(|p| p.id == safe_id) {
            if !rp.name.trim().is_empty() {
                existing.name = rp.name;
            }
            if !rp.ddo_code.trim().is_empty() {
                existing.ddo_code = rp.ddo_code;
            }
            let (safe_path, _) =
                resolve_safe_db_path(&existing.db_path, base_dir, default_db_path, &safe_id);
            existing.db_path = safe_path.display().to_string();
        } else {
            let local_path = default_path_for_profile(base_dir, default_db_path, &safe_id);
            merged.profiles.push(OfficeProfile {
                id: safe_id,
                name: rp.name,
                ddo_code: rp.ddo_code,
                db_path: local_path.display().to_string(),
                is_active: false,
            });
        }
    }
    for p in &mut merged.profiles {
        p.is_active = p.id == merged.active_id;
    }
    save_registry(base_dir, &merged)
}

pub fn save_registry(base_dir: &Path, reg: &ProfilesRegistry) -> Result<(), String> {
    fs::create_dir_all(base_dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_vec_pretty(reg).map_err(|e| e.to_string())?;
    fs::write(registry_path(base_dir), json).map_err(|e| e.to_string())
}

pub fn create_profile(
    base_dir: &Path,
    default_db_path: &Path,
    name: &str,
    ddo_code: &str,
) -> Result<OfficeProfile, String> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err("Profile / Office name is required.".into());
    }
    let mut reg = load_registry(base_dir, default_db_path);
    let mut id = sanitize_profile_id(clean_name);
    let base_id = id.clone();
    let mut n = 2;
    while reg.profiles.iter().any(|p| p.id == id) {
        id = format!("{}_{}", base_id, n);
        n += 1;
    }
    let profile_dir = base_dir.join("profiles").join(&id);
    fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;
    let db_path = profile_dir.join("wbifms.db");
    let profile = OfficeProfile {
        id: id.clone(),
        name: clean_name.to_string(),
        ddo_code: ddo_code.trim().to_ascii_uppercase(),
        db_path: db_path.display().to_string(),
        is_active: false,
    };
    reg.profiles.push(profile.clone());
    save_registry(base_dir, &reg)?;
    Ok(profile)
}

pub fn set_active_profile(
    base_dir: &Path,
    default_db_path: &Path,
    profile_id: &str,
) -> Result<OfficeProfile, String> {
    let mut reg = load_registry(base_dir, default_db_path);
    let Some(target) = reg.profiles.iter().find(|p| p.id == profile_id).cloned() else {
        return Err(format!("Profile '{}' not found.", profile_id));
    };
    reg.active_id = target.id.clone();
    for p in &mut reg.profiles {
        p.is_active = p.id == reg.active_id;
    }
    save_registry(base_dir, &reg)?;
    let mut active = target;
    active.is_active = true;
    Ok(active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heals_windows_path_and_merges_remote_profiles_safely() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_profiles_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::create_dir_all(&dir);
        let default_db = dir.join("wbifms.db");

        // Simulate a poisoned profiles.json synced from Windows
        let poisoned = serde_json::json!({
            "active_id": "default",
            "profiles": [
                {
                    "id": "default",
                    "name": "BDO Office",
                    "ddo_code": "NADBDO001",
                    "db_path": "C:\\Users\\user\\AppData\\Local\\gov.wb\\wbifms-desktop\\data\\wbifms.db",
                    "is_active": true
                }
            ]
        });
        fs::write(registry_path(&dir), serde_json::to_vec(&poisoned).unwrap()).unwrap();

        let healed = load_registry(&dir, &default_db);
        assert_eq!(healed.profiles[0].db_path, default_db.display().to_string());

        // Simulate Google Drive merging a remote Windows profiles.json with a 2nd office
        let remote = serde_json::json!({
            "active_id": "office_2",
            "profiles": [
                {
                    "id": "default",
                    "name": "Renamed BDO",
                    "ddo_code": "NADBDO009",
                    "db_path": "C:\\Windows\\Path\\wbifms.db",
                    "is_active": false
                },
                {
                    "id": "office_2",
                    "name": "Second Office",
                    "ddo_code": "NADBDO002",
                    "db_path": "C:\\Windows\\Path\\office_2.db",
                    "is_active": true
                }
            ]
        });
        merge_remote_profiles_safely(&dir, &default_db, &serde_json::to_vec(&remote).unwrap())
            .unwrap();
        let after = load_registry(&dir, &default_db);
        assert_eq!(after.profiles.len(), 2);
        assert_eq!(after.profiles[0].name, "Renamed BDO");
        assert_eq!(after.profiles[0].db_path, default_db.display().to_string());
        assert_eq!(
            after.profiles[1].db_path,
            dir.join("profiles").join("office_2").join("wbifms.db").display().to_string()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
