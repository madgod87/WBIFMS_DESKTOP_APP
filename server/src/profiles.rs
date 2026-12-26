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

pub fn load_registry(base_dir: &Path, default_db_path: &Path) -> ProfilesRegistry {
    let path = registry_path(base_dir);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut reg) = serde_json::from_str::<ProfilesRegistry>(&raw) {
            if !reg.profiles.is_empty() {
                for p in &mut reg.profiles {
                    p.is_active = p.id == reg.active_id;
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
