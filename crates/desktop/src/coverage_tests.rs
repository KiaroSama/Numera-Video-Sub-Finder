use crate::{
    command_tests::{project, workspace},
    files, jobs, preview_transport,
    state::{Host, Job, JobStatus, display_name, lock, path_text},
    updates, visual_retry,
};
use nvsf_core::Rect;
use std::{
    path::Path,
    sync::{Arc, Mutex, atomic::Ordering},
    time::Duration,
};
use tauri::Manager;

fn expect_response_err(result: std::result::Result<tauri::ipc::Response, String>) -> String {
    match result {
        Err(err) => err,
        Ok(_) => panic!("expected IPC error response"),
    }
}

#[test]
fn preview_transport_and_thumbnail_reject_invalid_bounds_and_state() {
    let (_dir, app) = workspace();
    let host = app.state::<Host>();
    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_thumbnail(host.clone(), "missing".into(), 400_000_000_000),
    ));
    assert!(err.contains("timestamp"));

    host.0.model_busy.store(true, Ordering::Release);
    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_thumbnail(host.clone(), "missing".into(), 0),
    ));
    assert!(err.contains("unavailable"));
    host.0.model_busy.store(false, Ordering::Release);

    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_thumbnail(host.clone(), "missing".into(), 100),
    ));
    assert!(!err.is_empty());

    // Source token miss / invalid step / invalid timestamp / cancel guards.
    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_transport(host.clone(), "missing".into(), 0, 0, Some(false)),
    ));
    assert!(!err.is_empty());

    let src = _dir.path().join("fake.mp4");
    std::fs::write(&src, b"not-a-video").unwrap();
    let token = host.token("src");
    lock(&host.0.sources).unwrap().insert(token.clone(), src);

    assert!(
        tauri::async_runtime::block_on(preview_transport::preview_transport(
            host.clone(),
            token.clone(),
            0,
            -2,
            Some(false),
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(preview_transport::preview_transport(
            host.clone(),
            token.clone(),
            0,
            3,
            Some(true),
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(preview_transport::preview_transport(
            host.clone(),
            token.clone(),
            400_000_000_000,
            0,
            Some(false),
        ))
        .is_err()
    );
    host.0.source_busy.store(true, Ordering::Release);
    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_transport(host.clone(), token.clone(), 0, 0, Some(false)),
    ));
    assert!(err.contains("already being decoded"));
    host.0.source_busy.store(false, Ordering::Release);

    host.0.model_busy.store(true, Ordering::Release);
    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_transport(host.clone(), token.clone(), 0, 0, Some(false)),
    ));
    assert!(err.contains("Wait for resource operations"));
    host.0.model_busy.store(false, Ordering::Release);

    // Invalid media fails closed after preview worker error (with_source_preview resets source_cancel).
    let err = expect_response_err(tauri::async_runtime::block_on(
        preview_transport::preview_transport(host.clone(), token, 0, 0, Some(true)),
    ));
    assert!(!err.is_empty());
}

#[test]
fn visual_retry_commands_enforce_opt_in_busy_and_project_guards() {
    let (_dir, app) = workspace();
    let host = app.state::<Host>();

    assert!(visual_retry::cancel_visual_retry(host.clone()).is_err());
    host.0.model_busy.store(true, Ordering::Release);
    assert!(visual_retry::cancel_visual_retry(host.clone()).is_ok());
    assert!(host.0.model_cancel.load(Ordering::Acquire));
    host.0.model_busy.store(false, Ordering::Release);
    host.0.model_cancel.store(false, Ordering::Release);

    assert!(
        tauri::async_runtime::block_on(visual_retry::install_visual_retry(host.clone(), false))
            .is_err()
    );

    let bad_rect = Rect {
        x: 0.9,
        y: 0.9,
        width: 0.5,
        height: 0.5,
        start_ms: None,
        end_ms: None,
    };
    let good_rect = Rect {
        x: 0.0,
        y: 0.7,
        width: 1.0,
        height: 0.3,
        start_ms: None,
        end_ms: None,
    };
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            "missing".into(),
            1,
            0,
            good_rect,
            false,
            None,
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            "missing".into(),
            1,
            0,
            bad_rect,
            true,
            None,
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            "missing".into(),
            1,
            0,
            good_rect,
            true,
            None,
        ))
        .is_err()
    );

    let src = _dir.path().join("src.mp4");
    std::fs::write(&src, b"bytes").unwrap();
    let token = host.token("src");
    lock(&host.0.sources).unwrap().insert(token.clone(), src);
    let err = tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
        host.clone(),
        token,
        1,
        0,
        good_rect,
        true,
        None,
    ))
    .unwrap_err();
    assert!(err.contains("review project"));
}

#[test]
fn jobs_status_control_catalog_and_doctor_cover_idle_and_active_guards() {
    let (_dir, app) = workspace();
    let host = app.state::<Host>();

    let idle = jobs::job_status(host.clone()).unwrap();
    assert_eq!(idle.state, "idle");
    assert!(jobs::control_job(host.clone(), "none".into(), "cancel".into()).is_err());

    let catalog = tauri::async_runtime::block_on(jobs::model_catalog(host.clone())).unwrap();
    assert!(!catalog.is_empty());

    let doc = tauri::async_runtime::block_on(jobs::doctor(host.clone())).unwrap();
    assert!(!doc.platform.is_empty());
    assert!(!doc.dependencies.is_empty());

    // Start job rejects dirty review and invalid tokens.
    let mut cfg = project().config;
    cfg.input = _dir.path().join("missing.mp4").to_string_lossy().into();
    cfg.output = _dir.path().join("out.srt").to_string_lossy().into();
    host.0.unsaved.store(true, Ordering::Release);
    host.0.extract_only_dirty.store(false, Ordering::Release);
    assert!(
        tauri::async_runtime::block_on(jobs::start_job(
            host.clone(),
            "missing".into(),
            "missing".into(),
            cfg.clone(),
        ))
        .is_err()
    );
    assert!(jobs::launch(&host, cfg.clone(), None).is_err());
    host.0.unsaved.store(false, Ordering::Release);
    host.0.model_busy.store(true, Ordering::Release);
    assert!(jobs::launch(&host, cfg.clone(), None).is_err());
    host.0.model_busy.store(false, Ordering::Release);
    assert!(
        tauri::async_runtime::block_on(jobs::start_job(
            host.clone(),
            "missing".into(),
            "missing".into(),
            cfg,
        ))
        .is_err()
    );

    // Control actions on a live parked worker thread cover pause/resume/cancel/invalid.
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let handle = std::thread::spawn(move || {
        let _ = rx.recv_timeout(Duration::from_secs(5));
        let _ = done_tx.send(());
    });
    let control = nvsf_app::Control::default();
    let status = Arc::new(Mutex::new(JobStatus {
        id: "job-1".into(),
        state: "running".into(),
        ..JobStatus::default()
    }));
    *lock(&host.0.job).unwrap() = Some(Job {
        id: "job-1".into(),
        control: control.clone(),
        status,
        done: done_rx,
        thread: Some(handle),
    });
    assert_eq!(jobs::job_status(host.clone()).unwrap().id, "job-1");
    assert!(jobs::control_job(host.clone(), "wrong".into(), "pause".into()).is_err());
    assert!(jobs::control_job(host.clone(), "job-1".into(), "bogus".into()).is_err());
    assert!(jobs::control_job(host.clone(), "job-1".into(), "pause".into()).is_ok());
    assert!(control.pause.load(Ordering::Acquire));
    assert!(jobs::control_job(host.clone(), "job-1".into(), "resume".into()).is_ok());
    assert!(!control.pause.load(Ordering::Acquire));
    assert!(jobs::control_job(host.clone(), "job-1".into(), "cancel".into()).is_ok());
    assert!(control.cancel.load(Ordering::Acquire));
    let _ = tx.send(());
    if let Some(mut job) = lock(&host.0.job).unwrap().take()
        && let Some(t) = job.thread.take()
    {
        let _ = t.join();
    }
}

#[test]
fn files_updates_and_state_helpers_cover_validation_and_error_paths() {
    let (dir, app) = workspace();
    let host = app.state::<Host>();

    assert_eq!(files::project_filename("demo.nvsf.json"), "demo.nvsf");
    assert_eq!(files::project_filename("demo.nvsf"), "demo.nvsf");
    assert_eq!(files::project_filename("demo.json"), "demo.nvsf");
    assert_eq!(files::project_filename("demo"), "demo.nvsf");
    assert_eq!(display_name(Path::new("/a/b/video.mp4")), "video.mp4");
    assert!(path_text(dir.path()).is_ok());

    assert!(host.source("missing").is_err());
    assert!(host.destination("missing").is_err());
    assert!(host.source_path_for_token("missing").is_none());

    let missing_file = dir.path().join("nope.mp4");
    let tok = host.token("src");
    lock(&host.0.sources)
        .unwrap()
        .insert(tok.clone(), missing_file);
    assert!(host.source(&tok).is_err());

    assert!(files::current_project(host.clone()).unwrap().is_none());
    assert!(
        tauri::async_runtime::block_on(files::bind_project_source(host.clone()))
            .unwrap()
            .is_none()
    );

    let out_path = dir.path().join("out.srt");
    let dest = files::grant_output(&host, &out_path).unwrap();
    assert_eq!(dest.name, "out.srt");
    let bad_proj = dir.path().join("bad.nvsf.json");
    std::fs::write(&bad_proj, b"invalid").unwrap();
    assert!(files::open_project_file(&host, &bad_proj).is_err());

    // Updates status, preference toggle, and cancel call.
    let st = updates::update_status(host.clone()).unwrap();
    assert_eq!(st.state, "idle");
    let st_off = updates::set_update_checks(host.clone(), false).unwrap();
    assert!(!st_off.enabled);
    let st_on = updates::set_update_checks(host.clone(), true).unwrap();
    assert!(st_on.enabled);
    updates::cancel_update(host.clone());

    // State wait_to_close happy path & busy shutdown guard.
    assert!(tauri::async_runtime::block_on(host.wait_to_close(Duration::from_secs(1))).unwrap());
    assert!(host.0.closing.load(Ordering::Acquire));
    assert!(host.ensure_idle().is_err());
    host.0.closing.store(false, Ordering::Release);
    host.0.maintenance.installing.store(true, Ordering::Release);
    assert!(!host.shutdown());
    host.0
        .maintenance
        .installing
        .store(false, Ordering::Release);
    assert!(host.shutdown());
}

#[test]
fn runtime_repair_visual_retry_recognition_and_host_guards_fail_closed() {
    let (dir, app) = workspace();
    let host = app.state::<Host>();

    // runtime_manager::repair_runtimes requires consent and clean unsaved state.
    let err = tauri::async_runtime::block_on(crate::runtime_manager::repair_runtimes(
        host.clone(),
        false,
    ))
    .expect_err("consent required");
    assert!(err.contains("approval"));
    host.0.unsaved.store(true, Ordering::Release);
    assert!(
        tauri::async_runtime::block_on(crate::runtime_manager::repair_runtimes(host.clone(), true))
            .is_err()
    );
    host.0.unsaved.store(false, Ordering::Release);

    // visual_retry::propose_visual_retry fail-closed branches (no AI/network).
    let valid_rect = Rect::default();
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            "missing".into(),
            1,
            0,
            valid_rect,
            false,
            None,
        ))
        .is_err()
    );
    let bad_rect = Rect {
        x: 0.9,
        y: 0.9,
        width: 0.5,
        height: 0.5,
        start_ms: None,
        end_ms: None,
    };
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            "missing".into(),
            1,
            0,
            bad_rect,
            true,
            None,
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            "missing".into(),
            1,
            0,
            valid_rect,
            true,
            None,
        ))
        .is_err()
    );
    let src = dir.path().join("fake-vid.mp4");
    std::fs::write(&src, b"not-a-real-video").expect("write fake vid");
    let token = host.token("src");
    lock(&host.0.sources)
        .unwrap()
        .insert(token.clone(), src.clone());
    assert!(
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            token.clone(),
            1,
            0,
            valid_rect,
            true,
            None,
        ))
        .is_err()
    );
    let mut proj = project();
    proj.source_hash = "0".repeat(64);
    lock(&host.0.project).unwrap().replace(proj.clone());
    let err = tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
        host.clone(),
        token.clone(),
        1,
        0,
        valid_rect,
        true,
        None,
    ))
    .expect_err("hash mismatch");
    assert!(err.contains("fingerprint"));

    proj.source_hash = nvsf_app::storage::hash_file(&src).expect("hash");
    lock(&host.0.project).unwrap().replace(proj);
    // model_manager::begin clears pre-set model_cancel before checking assistant availability.
    let err = tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
        host.clone(),
        token.clone(),
        1,
        0,
        valid_rect,
        true,
        None,
    ))
    .expect_err("missing assistant/invalid media");
    assert!(!err.is_empty());

    // recognition::suggest_regions rejects unknown language, missing token, busy, and corrupt video.
    assert!(
        tauri::async_runtime::block_on(crate::recognition::suggest_regions(
            host.clone(),
            token.clone(),
            "no-such-lang".into(),
            None,
        ))
        .is_err()
    );
    assert!(
        tauri::async_runtime::block_on(crate::recognition::suggest_regions(
            host.clone(),
            "missing".into(),
            "en".into(),
            None,
        ))
        .is_err()
    );
    host.0.model_busy.store(true, Ordering::Release);
    assert!(
        tauri::async_runtime::block_on(crate::recognition::suggest_regions(
            host.clone(),
            token.clone(),
            "en".into(),
            None,
        ))
        .is_err()
    );
    assert!(host.ensure_idle().is_err());
    assert!(!host.shutdown());
    host.0.model_busy.store(false, Ordering::Release);

    // Corrupt non-media source fails cleanly in suggest_regions.
    assert!(
        tauri::async_runtime::block_on(crate::recognition::suggest_regions(
            host.clone(),
            token,
            "en".into(),
            None,
        ))
        .is_err()
    );

    // Host destination missing token and source_busy shutdown guard.
    assert!(host.destination("missing-out").is_err());
    host.0.source_busy.store(true, Ordering::Release);
    assert!(!host.shutdown());
    host.0.source_busy.store(false, Ordering::Release);
}
