fn main() {
    #[cfg(target_os = "macos")]
    {
        if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
            let plist_path = std::path::Path::new(&manifest_dir).join("Info.plist");
            if plist_path.exists() {
                println!("cargo:rerun-if-changed={}", plist_path.display());
                println!(
                    "cargo:rustc-link-arg-bin=avi=-Wl,-sectcreate,__TEXT,__info_plist,{}",
                    plist_path.display()
                );
            }
        }
    }
    tauri_build::build()
}
