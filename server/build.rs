use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(output) = Command::new("where").arg("rc.exe").output() {
        if output.status.success() {
            if let Some(first) = String::from_utf8_lossy(&output.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }

    None
}

fn embed_windows_icon(out_dir: &Path) {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icons_dir = manifest_dir.join("icons");
    let rc_file = icons_dir.join("app_icon.rc");
    let ico_file = icons_dir.join("app_icon.ico");
    if !rc_file.exists() || !ico_file.exists() {
        println!(
            "cargo:warning=app_icon.rc or app_icon.ico missing; skipping Windows icon embedding"
        );
        return;
    }

    let res_file = out_dir.join("app_icon.res");

    let Some(rc_exe) = find_rc_exe() else {
        panic!("Windows Resource Compiler (rc.exe) not found. Install Windows 10/11 SDK to embed wbifms-desktop.exe icon.");
    };

    let status = Command::new(&rc_exe)
        .current_dir(&icons_dir)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg("app_icon.rc")
        .status()
        .unwrap_or_else(|e| panic!("Failed running {}: {}", rc_exe.display(), e));

    if !status.success() {
        panic!("rc.exe failed with exit status: {}", status);
    }

    println!(
        "cargo:rustc-link-arg-bin=wbifms-desktop={}",
        res_file.display()
    );
}

fn main() {
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-changed=../templates");
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=icons/app_icon.ico");
    println!("cargo:rerun-if-changed=icons/app_icon.rc");

    // Ensure ../dist exists so `rust-embed` compiles even before `npm run build`
    let dist_dir = Path::new("../dist");
    if !dist_dir.exists() {
        let _ = std::fs::create_dir_all(dist_dir);
    }

    // Optional bundled emblem image if placed at ../templates/emblem.png
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out_dir.join("bundled_emblem.rs");
    let emblem_path = Path::new("../templates/emblem.png");
    let code = if emblem_path.exists() {
        let abs = std::fs::canonicalize(emblem_path).expect("canonicalize emblem.png");
        format!(
            "pub const BUNDLED_EMBLEM_PNG: Option<&[u8]> = Some(include_bytes!({:?}));",
            abs.display().to_string()
        )
    } else {
        "pub const BUNDLED_EMBLEM_PNG: Option<&[u8]> = None;".to_string()
    };
    std::fs::write(dest, code).expect("write bundled_emblem.rs");

    // Optional embedded gzip-compressed Typst binary (set WBIFMS_EMBED_TYPST_GZ=/path/to/typst.exe.gz)
    // Shared automatically by both standalone wbifms-desktop.exe and Tauri wbifms-tauri.exe!
    println!("cargo:rerun-if-env-changed=WBIFMS_EMBED_TYPST_GZ");
    let typst_rs = out_dir.join("bundled_typst.rs");
    let typst_code = if let Ok(gz_env) = env::var("WBIFMS_EMBED_TYPST_GZ") {
        let gz_path = Path::new(gz_env.trim());
        if !gz_env.trim().is_empty() && gz_path.exists() {
            let abs = std::fs::canonicalize(gz_path).expect("canonicalize WBIFMS_EMBED_TYPST_GZ");
            println!("cargo:rerun-if-changed={}", abs.display());
            format!(
                "pub const BUNDLED_TYPST_GZ: Option<&[u8]> = Some(include_bytes!({:?}));",
                abs.display().to_string()
            )
        } else {
            println!(
                "cargo:warning=WBIFMS_EMBED_TYPST_GZ={} does not exist; building without embedded Typst",
                gz_env
            );
            "pub const BUNDLED_TYPST_GZ: Option<&[u8]> = None;".to_string()
        }
    } else {
        "pub const BUNDLED_TYPST_GZ: Option<&[u8]> = None;".to_string()
    };
    std::fs::write(typst_rs, typst_code).expect("write bundled_typst.rs");

    // Embed Windows application icon + VERSIONINFO into wbifms-desktop.exe
    embed_windows_icon(&out_dir);
}
