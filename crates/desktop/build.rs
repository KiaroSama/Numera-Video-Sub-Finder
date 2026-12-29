fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=capabilities-e2e");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        // Export discrete-GPU hints for NVIDIA Optimus and AMD PowerXpress on x64 and arm64.
        println!("cargo:rustc-link-arg-bins=/EXPORT:NvOptimusEnablement");
        println!("cargo:rustc-link-arg-bins=/EXPORT:AmdPowerXpressRequestHighPerformance");
    }
    let attributes = tauri_build::Attributes::new().windows_attributes(
        tauri_build::WindowsAttributes::new().window_icon_path("icons/icon.ico"),
    );
    #[cfg(feature = "e2e")]
    let attributes = attributes.capabilities_path_pattern("capabilities-e2e/*.json");
    tauri_build::try_build(
        attributes.app_manifest(tauri_build::AppManifest::new().commands(&[
            "ui_ready",
            "window_minimize",
            "window_toggle_maximize",
            "window_is_maximized",
            "window_start_dragging",
            "window_close",
            "set_window_theme",
            "set_window_fullscreen",
            "bind_project_source",
            "set_unsaved",
            "save_project_as",
            "restart_app",
            "preview_initial_frame",
            "confirm_close",
            "update_status",
            "check_updates",
            "set_update_checks",
            "download_update",
            "install_update",
            "cancel_update",
            "save_update",
            "pick_source",
            "accept_dropped_paths",
            "choose_output",
            "preview_frame",
            "preview_transport",
            "preview_thumbnail",
            "start_job",
            "queue_list",
            "queue_add",
            "queue_remove",
            "queue_regrant",
            "queue_start",
            "pick_checkpoint",
            "job_status",
            "control_job",
            "current_project",
            "replace_project",
            "save_project",
            "export_project",
            "pick_project",
            "take_startup_project",
            "list_history",
            "open_history",
            "model_catalog",
            "language_catalog",
            "install_language",
            "import_language",
            "export_language",
            "remove_language",
            "get_preferences",
            "save_preferences",
            "pick_folder",
            "clear_cache",
            "open_repository",
            "install_models",
            "cancel_model_install",
            "import_model",
            "export_model",
            "doctor",
            "repair_runtimes",
            "log_graphics_renderer",
            "suggest_regions",
            "recognize_cue",
            "cue_evidence",
            "install_visual_retry",
            "cancel_visual_retry",
            "propose_visual_retry",
            #[cfg(feature = "e2e")]
            "e2e_fixture",
            #[cfg(feature = "e2e")]
            "e2e_drop_fixture",
            #[cfg(feature = "e2e")]
            "e2e_save_edits",
            #[cfg(feature = "e2e")]
            "e2e_focus",
            #[cfg(feature = "e2e")]
            "e2e_close_probe",
            #[cfg(feature = "e2e")]
            "e2e_request_close",
        ])),
    )
    .map_err(|error| {
        format!("Native desktop resources or command permissions are invalid: {error}").into()
    })
}
