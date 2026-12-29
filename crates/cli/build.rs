fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        println!("cargo:rustc-link-arg-bins=/EXPORT:NvOptimusEnablement");
        println!("cargo:rustc-link-arg-bins=/EXPORT:AmdPowerXpressRequestHighPerformance");
    }
    #[cfg(windows)]
    {
        let icon =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../desktop/icons/icon.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        assert!(
            icon.is_file(),
            "Generate the approved desktop icons before building the Windows CLI"
        );
        let mut resource = tauri_winres::WindowsResource::new();
        resource
            .set_icon_with_id(icon.to_str().expect("CLI icon path must be UTF-8"), "1")
            .set("ProductName", "Numera Video Sub Finder")
            .set("FileDescription", "Numera Video Sub Finder CLI")
            .set("OriginalFilename", "Numera-Video-Sub-Finder-cli.exe");
        resource
            .compile_for(&["Numera-Video-Sub-Finder-cli"])
            .expect("Windows CLI resources must compile successfully");
    }
}
