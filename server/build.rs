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
}
