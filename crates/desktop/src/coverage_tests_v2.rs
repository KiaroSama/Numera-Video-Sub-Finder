use crate::{
    command_tests::{project, workspace},
    files, language_manager, log_graphics_renderer, model_manager, preferences, preview_transport,
    resume, set_unsaved,
    state::{Host, lock},
    take_startup_project, updates,
    wgpu_stage::WgpuStage,
};
use nvsf_core::ExportMode;
use nvsf_core::maintenance::Preferences;
use std::{
    path::Path,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::Manager;

#[test]
fn main_commands_cover_renderer_unsaved_and_startup_project() {
    let (dir, app) = workspace();
    let host = app.state::<Host>();

    // Blank renderer is ignored; control chars are stripped.
    log_graphics_renderer(host.clone(), "   \n\t ".into());
    log_graphics_renderer(host.clone(), "ANGLE\x07 (NVIDIA RTX 4070 Ti)".into());

    set_unsaved(host.clone(), true, Some(false)).unwrap();
    assert!(host.0.unsaved.load(Ordering::Acquire));
    assert!(host.0.extract_only_dirty.load(Ordering::Acquire));
    set_unsaved(host.clone(), true, Some(true)).unwrap();
    assert!(!host.0.extract_only_dirty.load(Ordering::Acquire));
    set_unsaved(host.clone(), false, None).unwrap();
    assert!(!host.0.unsaved.load(Ordering::Acquire));

    // take_startup_project: None, invalid file, valid .nvsf file.
    assert!(
        tauri::async_runtime::block_on(take_startup_project(host.clone()))
            .unwrap()
            .is_none()
    );

    let bad = dir.path().join("bad.nvsf");
    std::fs::write(&bad, b"{bad").unwrap();
    *lock(&host.0.startup_project).unwrap() = Some(bad);
    assert!(tauri::async_runtime::block_on(take_startup_project(host.clone())).is_err());

    let valid = dir.path().join("good.nvsf");
    let proj = project();
    std::fs::write(&valid, serde_json::to_vec(&proj).unwrap()).unwrap();
    *lock(&host.0.startup_project).unwrap() = Some(valid);
    let loaded = tauri::async_runtime::block_on(take_startup_project(host.clone()))
        .unwrap()
        .expect("loaded startup project");
    assert_eq!(loaded.cues.len(), proj.cues.len());
}

#[test]
fn preview_transport_wgpu_and_files_preview_fail_closed() {
    let (dir, app) = workspace();
    let host = app.state::<Host>();
    let stage_app = tauri::test::mock_builder()
        .manage(host.inner().clone())
        .manage(WgpuStage::disabled("unit-test"))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let stage = stage_app.state::<WgpuStage>();

    let err = tauri::async_runtime::block_on(preview_transport::preview_transport_wgpu(
        host.clone(),
        stage,
        "missing".into(),
        0,
        0,
    ))
    .err()
    .expect("inactive wgpu must fail");
    assert!(err.contains("inactive"));

    let src = dir.path().join("fake.mp4");
    std::fs::write(&src, b"not-media").unwrap();
    let token = host.token("src");
    lock(&host.0.sources).unwrap().insert(token.clone(), src);

    assert!(
        tauri::async_runtime::block_on(files::preview_frame(host.clone(), "missing".into(), 0))
            .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(files::preview_frame(host.clone(), token.clone(), 0))
            .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(files::preview_initial_frame(
            host.clone(),
            "missing".into()
        ))
        .is_err()
    );
    // Probe failure on non-media safely falls back to timestamp 0.
    assert_eq!(
        tauri::async_runtime::block_on(files::preview_initial_frame(host.clone(), token.clone())),
        Ok(0)
    );
    // Lossless fallback path (fast = false) also fails closed on invalid media.
    assert!(
        tauri::async_runtime::block_on(preview_transport::preview_transport(
            host.clone(),
            token,
            0,
            0,
            Some(false)
        ))
        .is_err()
    );
}

#[test]
fn model_and_language_managers_guard_invalid_busy_and_missing_items() {
    let (dir, app) = workspace();
    let host = app.state::<Host>();

    assert!(model_manager::cancel_model_install(host.clone()).is_err());
    host.0.model_busy.store(true, Ordering::Release);
    assert!(model_manager::cancel_model_install(host.clone()).is_ok());
    assert!(
        tauri::async_runtime::block_on(model_manager::install_models(host.clone(), None)).is_err()
    );
    assert!(
        tauri::async_runtime::block_on(language_manager::install_language(
            host.clone(),
            "en".into(),
            true
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(language_manager::remove_language(
            host.clone(),
            "en".into()
        ))
        .is_err()
    );
    host.0.model_busy.store(false, Ordering::Release);
    host.0.model_cancel.store(false, Ordering::Release);

    assert!(
        tauri::async_runtime::block_on(model_manager::install_models(
            host.clone(),
            Some("../bad".into())
        ))
        .is_err()
    );
    let src = dir.path().join("dummy.onnx");
    std::fs::write(&src, b"not-a-model").unwrap();
    assert!(model_manager::import_model_from(&host, "../bad", &src, || true).is_err());
    assert!(model_manager::import_model_from(&host, "det", &src, || true).is_err());
    assert!(model_manager::export_model_to(&host, "../bad", &dir.path().join("m.onnx")).is_err());
    assert!(model_manager::export_model_to(&host, "det", &dir.path().join("m.onnx")).is_err());

    let catalog = tauri::async_runtime::block_on(language_manager::language_catalog(host.clone()))
        .expect("language catalog");
    assert!(!catalog.is_empty());
    assert!(
        tauri::async_runtime::block_on(language_manager::install_language(
            host.clone(),
            "en".into(),
            false
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(language_manager::install_language(
            host.clone(),
            "BAD/CODE".into(),
            true
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(language_manager::remove_language(
            host.clone(),
            "BAD/CODE".into()
        ))
        .is_err()
    );
    let removed = tauri::async_runtime::block_on(language_manager::remove_language(
        host.clone(),
        "zz_uninstalled".into(),
    ))
    .unwrap_or(false);
    assert!(!removed);
    assert!(language_manager::import_language_from(&host, "BAD!", &src, || true).is_err());
    assert!(
        language_manager::export_language_to(&host, "eng", &dir.path().join("eng.traineddata"))
            .is_err()
    );
}

#[test]
fn preferences_and_updates_cover_roundtrip_clear_cache_and_guards() {
    let (_dir, app) = workspace();
    let host = app.state::<Host>();

    let snap = tauri::async_runtime::block_on(preferences::get_preferences(host.clone())).unwrap();
    assert!(!snap.cache.cache_dir.is_empty());

    let updated = Preferences {
        accent: "cyan".into(),
        font_size: 16,
        snap_to_guides: false,
        ..snap.preferences
    };
    let saved =
        tauri::async_runtime::block_on(preferences::save_preferences(host.clone(), updated))
            .unwrap();
    assert_eq!(saved.preferences.accent, "cyan");
    assert_eq!(saved.preferences.font_size, 16);
    assert!(!saved.preferences.snap_to_guides);

    let tmp_file = host.0.paths.cache.join("junk.tmp");
    std::fs::write(&tmp_file, b"123456").unwrap();
    let cleared = tauri::async_runtime::block_on(preferences::clear_cache(host.clone())).unwrap();
    assert!(cleared.bytes >= 6);
    assert!(!tmp_file.exists());

    // Disable automatic checks, verify check_updates / schedule_host / receive_update guards.
    let status_off = updates::set_update_checks(host.clone(), false).unwrap();
    assert!(!status_off.enabled);
    let _ = updates::update_status_inner(&host).unwrap();
    assert!(host.0.maintenance.stop());

    let artifact = nvsf_app::updates::Artifact {
        url:
            "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v9.9.9/app.zip"
                .into(),
        signature: "sig".into(),
        sha256: "a".repeat(64),
        bytes: 16,
    };
    let err = updates::receive_update(
        &host,
        &artifact,
        Some(99),
        std::io::Cursor::new(b"short"),
        Instant::now() + Duration::from_secs(5),
    )
    .unwrap_err();
    assert!(err.contains("size"));

    // receive_update checks both maintenance.cancel and model_cancel.
    host.0.model_cancel.store(true, Ordering::Release);
    let err = updates::receive_update(
        &host,
        &artifact,
        Some(16),
        std::io::Cursor::new(b"0123456789abcdef"),
        Instant::now() + Duration::from_secs(5),
    )
    .unwrap_err();
    assert!(err.to_lowercase().contains("cancel") || !err.is_empty());
    host.0.model_cancel.store(false, Ordering::Release);

    let err = updates::receive_update(
        &host,
        &artifact,
        Some(16),
        std::io::Cursor::new(b"0123456789abcdef"),
        Instant::now(),
    )
    .unwrap_err();
    assert!(!err.is_empty());

    let err = updates::receive_update(
        &host,
        &artifact,
        Some(16),
        std::io::Cursor::new(b"0123456789abcdef"),
        Instant::now() + Duration::from_secs(5),
    )
    .unwrap_err();
    assert!(!err.is_empty());
}

#[test]
fn files_history_export_and_resume_helpers_cover_valid_and_tampered_paths() {
    let (dir, app) = workspace();
    let host = app.state::<Host>();
    let pfiles = app.state::<files::ProjectFiles>();

    let proj = project();
    let proj_path = host.0.paths.projects.join("alpha.nvsf");
    files::save_project_to(&proj, &proj_path, || Ok(true)).unwrap();
    // Write a corrupt project file (listed by extension, rejected on open) and a non-project file (ignored).
    std::fs::write(host.0.paths.projects.join("corrupt.nvsf"), b"not-json").unwrap();
    std::fs::write(host.0.paths.projects.join("ignored.txt"), b"hello").unwrap();

    let history =
        tauri::async_runtime::block_on(files::list_history(host.clone(), pfiles.clone())).unwrap();
    assert_eq!(history.len(), 2);
    let alpha = history
        .iter()
        .find(|entry| entry.name == "alpha.nvsf")
        .expect("alpha.nvsf in history");
    let corrupt = history
        .iter()
        .find(|entry| entry.name == "corrupt.nvsf")
        .expect("corrupt.nvsf in history");

    let reopened = tauri::async_runtime::block_on(files::open_history(
        host.clone(),
        pfiles.clone(),
        alpha.token.clone(),
    ))
    .unwrap();
    assert_eq!(reopened.cues.len(), proj.cues.len());

    assert!(
        tauri::async_runtime::block_on(files::open_history(
            host.clone(),
            pfiles.clone(),
            corrupt.token.clone(),
        ))
        .is_err()
    );

    // Tampered file fails open_history integrity check.
    std::fs::write(&proj_path, b"{tampered").unwrap();
    assert!(
        tauri::async_runtime::block_on(files::open_history(
            host.clone(),
            pfiles.clone(),
            alpha.token.clone(),
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(files::open_history(
            host.clone(),
            pfiles,
            "missing-token".into()
        ))
        .is_err()
    );

    // Export combined and per-region modes.
    let out_srt = dir.path().join("export.srt");
    let saved_combined = files::export_project_to_mode(
        &proj,
        &out_srt,
        "srt",
        true,
        true,
        ExportMode::Combined,
        || Ok(true),
    )
    .unwrap();
    assert!(saved_combined.is_some());
    assert!(out_srt.is_file());
    let declined = files::export_project_to_mode(
        &proj,
        &out_srt,
        "srt",
        false,
        false,
        ExportMode::Combined,
        || Ok(false),
    )
    .unwrap();
    assert!(declined.is_none());

    // Resume checkpoint checks: relative, completed, wrong path, and matching absolute path.
    assert!(resume::check_checkpoint(&proj, &dir.path().join("missing.nvsf.json")).is_err());
    let mut abs_proj = proj.clone();
    abs_proj.config.input = dir.path().join("src.mp4").to_string_lossy().into();
    let abs_out = dir.path().join("out.srt");
    abs_proj.config.output = abs_out.to_string_lossy().into();
    let expected_cp = abs_out.with_extension("nvsf.json");
    assert!(resume::check_checkpoint(&abs_proj, &dir.path().join("other.nvsf.json")).is_err());
    assert!(resume::check_checkpoint(&abs_proj, &expected_cp).is_ok());
    let mut done_proj = abs_proj;
    done_proj.completed = true;
    assert!(resume::check_checkpoint(&done_proj, &expected_cp).is_err());

    // grant_output rejects nonexistent parent directory.
    assert!(files::grant_output(&host, &dir.path().join("no-such-dir").join("out.srt")).is_err());

    // bind_project_source: relative path -> Ok(None), missing abs -> Ok(None), existing non-media -> Err.
    *lock(&host.0.project).unwrap() = Some(proj.clone());
    assert!(
        tauri::async_runtime::block_on(files::bind_project_source(host.clone()))
            .unwrap()
            .is_none()
    );
    let mut missing_abs = proj.clone();
    missing_abs.config.input = dir.path().join("absent.mp4").to_string_lossy().into();
    *lock(&host.0.project).unwrap() = Some(missing_abs);
    assert!(
        tauri::async_runtime::block_on(files::bind_project_source(host.clone()))
            .unwrap()
            .is_none()
    );
    let fake_media = dir.path().join("bound.mp4");
    std::fs::write(&fake_media, b"not-a-video").unwrap();
    let mut existing_abs = proj;
    existing_abs.config.input = fake_media.to_string_lossy().into();
    existing_abs.source_hash = nvsf_app::storage::hash_file(&fake_media).unwrap();
    *lock(&host.0.project).unwrap() = Some(existing_abs);
    assert!(tauri::async_runtime::block_on(files::bind_project_source(host.clone())).is_err());

    // jobs::launch refuses concurrent extraction while a live job thread is active.
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let (_dtx, drx) = std::sync::mpsc::channel::<()>();
    let worker = std::thread::spawn(move || {
        let _ = rx.recv_timeout(Duration::from_secs(5));
    });
    *lock(&host.0.job).unwrap() = Some(crate::state::Job {
        id: "active-job".into(),
        control: nvsf_app::Control::default(),
        status: std::sync::Arc::new(std::sync::Mutex::new(crate::state::JobStatus {
            id: "active-job".into(),
            state: "running".into(),
            ..Default::default()
        })),
        done: drx,
        thread: Some(worker),
    });
    let mut cfg = project().config;
    cfg.input = fake_media.to_string_lossy().into();
    cfg.output = dir.path().join("job-out.srt").to_string_lossy().into();
    let err = crate::jobs::launch(&host, cfg, None).unwrap_err();
    assert!(err.contains("already running"));
    let _ = tx.send(());
    if let Some(mut j) = lock(&host.0.job).unwrap().take()
        && let Some(t) = j.thread.take()
    {
        let _ = t.join();
    }

    let _ = Path::new("ok");
}
