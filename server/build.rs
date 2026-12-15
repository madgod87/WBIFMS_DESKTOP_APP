use std::env;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-changed=../templates");
    println!("cargo:rerun-if-changed=icons");

    // Ensure ../dist exists so `rust-embed` compiles even before `npm run build`
    let dist_dir = Path::new("../dist");
    if !dist_dir.exists() {
        let _ = std::fs::create_dir_all(dist_dir);
    }

    // Optional bundled emblem image if placed at ../templates/emblem.png
    let out_dir = env::var("OUT_DIR").unwrap();
    let dest = Path::new(&out_dir).join("bundled_emblem.rs");
    let emblem_path = Path::new("../templates/emblem.png");
    let code = if emblem_path.exists() {
        let abs = std::fs::canonicalize(emblem_path).unwrap();
        format!(
            "pub const BUNDLED_EMBLEM_PNG: Option<&[u8]> = Some(include_bytes!({:?}));",
            abs.display().to_string()
        )
    } else {
        "pub const BUNDLED_EMBLEM_PNG: Option<&[u8]> = None;".to_string()
    };
    std::fs::write(dest, code).unwrap();
}
