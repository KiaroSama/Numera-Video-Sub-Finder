use crate::{
    files, language_manager, queue, recognition, runtime_manager,
    state::{Host, lock},
    updates, visual_retry,
};
use nvsf_core::{Cue, ExtractConfig, MediaInfo, Project, Rect};
use std::sync::atomic::Ordering;
use tauri::Manager;

#[path = "export_confirmation_tests.rs"]
mod export_confirmation_tests;

pub(crate) fn workspace() -> (tempfile::TempDir, tauri::App<tauri::test::MockRuntime>) {
    let directory = tempfile::tempdir().unwrap();
    let paths = nvsf_app::Paths::new(Some(directory.path())).unwrap();
    let log = nvsf_app::logging::Log::new(&paths, "nvsf-desktop");
    let app = tauri::test::mock_builder()
        .manage(Host::new(paths, log))
        .manage(files::ProjectFiles::default())
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    (directory, app)
}

pub(crate) fn project() -> Project {
    Project {
        schema: 1,
        source_hash: "a".repeat(64),
        config_hash: "b".repeat(64),
        model_hash: "c".repeat(64),
        config: ExtractConfig {
            input: "/media/input.mp4".into(),
            output: "/media/output.srt".into(),
            ..Default::default()
        },
        media: MediaInfo {
            width: 1920,
            height: 1080,
            duration_ms: Some(10_000),
            codec: "h264".into(),
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
            fps: None,
        },
        cues: vec![Cue::new(1, 0, 0, 1000, "Original".into()).unwrap()],
        processed_ms: 1500,
        active_appearances: vec![],
        guides: Vec::new(),
        completed: false,
        warnings: vec![],
    }
}

#[path = "project_setup_tests.rs"]
mod project_setup_tests;

#[test]
fn desktop_workflow_commands_are_registered_in_both_manifests() {
    for command in [
        "save_project_as",
        "restart_app",
        "preview_initial_frame",
        "preview_transport",
        "confirm_close",
        "bind_project_source",
        "set_window_theme",
        "set_window_fullscreen",
        "window_minimize",
        "window_toggle_maximize",
        "window_is_maximized",
        "window_start_dragging",
        "window_close",
        "open_repository",
    ] {
        let entry = format!("\"{command}\"");
        assert!(include_str!("../build.rs").contains(&entry), "{command}");
        assert!(
            include_str!("../permissions/workspace.toml").contains(&entry),
            "{command}"
        );
    }
}

#[test]
fn cue_corrections_cannot_change_project_identity_or_extraction_state() {
    let (_directory, app) = workspace();
    let host = app.state::<Host>();
    let initial = project();
    assert!(files::current_project(host.clone()).unwrap().is_none());
    let replace = |project| {
        tauri::async_runtime::block_on(files::replace_project(
            host.clone(),
            app.state(),
            project,
            None,
        ))
    };
    assert!(replace(initial.clone()).is_err());
    *lock(&host.inner().0.project).unwrap() = Some(initial.clone());
    let mut corrected = initial.clone();
    corrected.cues[0].text = "Corrected فارسی 日本".into();
    corrected.cues[0].edited = true;
    corrected.processed_ms = 9000;
    corrected.completed = true;
    replace(corrected).unwrap();
    let current = files::current_project(host.clone()).unwrap().unwrap();
    assert_eq!(current.cues[0].text, "Corrected فارسی 日本");
    assert!(current.cues[0].edited);
    assert_eq!(current.processed_ms, initial.processed_ms);
    assert!(!current.completed);
    let before = serde_json::to_vec(&current).unwrap();
    for field in ["source", "config", "model", "settings", "cue"] {
        let mut invalid = current.clone();
        match field {
            "source" => invalid.source_hash = "d".repeat(64),
            "config" => invalid.config_hash = "d".repeat(64),
            "model" => invalid.model_hash = "d".repeat(64),
            "settings" => invalid.config.language = "fa".into(),
            _ => invalid.cues[0].end_ms = 0,
        }
        assert!(replace(invalid).is_err());
        assert_eq!(
            serde_json::to_vec(&files::current_project(host.clone()).unwrap().unwrap()).unwrap(),
            before
        );
    }
}

#[test]
fn history_grants_expire_on_refresh_and_open_preserves_saved_corrections() {
    let (_directory, app) = workspace();
    let host = app.state::<Host>();
    let mut saved = project();
    saved.cues[0].text = "Saved فارسی 日本".into();
    nvsf_app::storage::save_project(&saved, &host.inner().0.paths.projects.join("review.json"))
        .unwrap();
    std::fs::write(
        host.inner().0.paths.projects.join("ignored.srt"),
        b"not a project",
    )
    .unwrap();
    std::fs::create_dir(host.inner().0.paths.projects.join("directory.json")).unwrap();
    let list = || tauri::async_runtime::block_on(files::list_history(host.clone(), app.state()));
    let open = |token| {
        tauri::async_runtime::block_on(files::open_history(host.clone(), app.state(), token))
    };
    let entries = list().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "review.json");
    let old = entries[0].token.clone();
    let token = list().unwrap()[0].token.clone();
    assert_ne!(token, old);
    assert!(open(old).is_err());
    assert_eq!(open(token.clone()).unwrap().cues, saved.cues);
    assert_eq!(
        files::current_project(host.clone()).unwrap().unwrap().cues,
        saved.cues
    );
    host.inner().0.source_busy.store(true, Ordering::Release);
    assert!(open(token).is_err());
    host.inner().0.source_busy.store(false, Ordering::Release);
}

#[test]
fn queue_removal_persists_and_refuses_running_or_unknown_records() {
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("source.mp4");
    let output = directory.path().join("result.srt");
    let config = ExtractConfig {
        input: source.to_str().unwrap().into(),
        output: output.to_str().unwrap().into(),
        ..Default::default()
    };
    {
        let mut store = lock(&host.inner().0.queue).unwrap();
        store.file.records.push(queue::Record {
            id: "saved".into(),
            source,
            output,
            source_hash: "a".repeat(64),
            config,
            checkpoint: None,
            state: "running".into(),
            error: None,
        });
        store.save(&host.inner().0.paths.root).unwrap();
    }
    assert!(
        tauri::async_runtime::block_on(queue::queue_remove(host.clone(), "saved".into())).is_err()
    );
    assert_eq!(
        tauri::async_runtime::block_on(queue::queue_list(host.clone()))
            .unwrap()
            .len(),
        1
    );
    queue::mark(host.inner(), "saved", "cancelled", None).unwrap();
    assert!(
        tauri::async_runtime::block_on(queue::queue_remove(host.clone(), "unknown".into()))
            .is_err()
    );
    let queue_path = host.inner().0.paths.root.join("desktop-queue.json");
    let original = std::fs::read(&queue_path).unwrap();
    let backup = directory.path().join("preserved-queue.json");
    std::fs::rename(&queue_path, &backup).unwrap();
    std::fs::create_dir(&queue_path).unwrap();
    assert!(
        tauri::async_runtime::block_on(queue::queue_remove(host.clone(), "saved".into())).is_err()
    );
    let retained = tauri::async_runtime::block_on(queue::queue_list(host.clone())).unwrap();
    assert_eq!(retained.len(), 1);
    assert_eq!(retained[0].id, "saved");
    assert_eq!(retained[0].state, "cancelled");
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    std::fs::remove_dir(&queue_path).unwrap();
    std::fs::rename(&backup, &queue_path).unwrap();
    assert!(
        tauri::async_runtime::block_on(queue::queue_remove(host.clone(), "saved".into()))
            .unwrap()
            .is_empty()
    );
    let persisted: serde_json::Value = serde_json::from_slice(
        &std::fs::read(host.inner().0.paths.root.join("desktop-queue.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(persisted["records"], serde_json::json!([]));
}

#[test]
fn restored_queue_start_checks_grants_checkpoint_and_identity_before_launch() {
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("saved source.mp4");
    let output = directory.path().join("saved output.srt");
    std::fs::write(&source, b"saved source bytes").unwrap();
    let fingerprint = nvsf_app::storage::hash_file(&source).unwrap();
    let config = ExtractConfig {
        input: source.to_str().unwrap().into(),
        output: output.to_str().unwrap().into(),
        ..Default::default()
    };
    let record = queue::Record {
        id: "restored".into(),
        source: source.clone(),
        output: output.clone(),
        source_hash: fingerprint.clone(),
        config: config.clone(),
        checkpoint: None,
        state: "interrupted".into(),
        error: None,
    };
    let start_error = || {
        let result =
            tauri::async_runtime::block_on(queue::queue_start(host.clone(), "restored".into()));
        assert!(
            lock(&host.inner().0.job).unwrap().is_none(),
            "rejected admission must not launch a worker"
        );
        result.err().unwrap()
    };
    assert_eq!(start_error(), "Queue record not found");
    {
        let mut store = lock(&host.inner().0.queue).unwrap();
        store.file.records.push(record);
        store.save(&host.inner().0.paths.root).unwrap();
    }
    assert_eq!(
        start_error(),
        "Regrant the source and output with native pickers before starting this restored job"
    );
    lock(&host.inner().0.sources)
        .unwrap()
        .insert("source".into(), source.clone());
    lock(&host.inner().0.destinations)
        .unwrap()
        .insert("output".into(), output.clone());
    lock(&host.inner().0.queue).unwrap().grants.insert(
        "restored".into(),
        queue::Grant {
            source: crate::state::Source {
                token: "source".into(),
                name: "saved source.mp4".into(),
                fingerprint,
                media: project().media,
            },
            output: crate::state::Destination {
                token: "output".into(),
                name: "saved output.srt".into(),
            },
        },
    );
    host.inner().0.unsaved.store(true, Ordering::Release);
    assert_eq!(
        start_error(),
        "Save current corrections before starting/resuming a queue entry"
    );
    host.inner().0.unsaved.store(false, Ordering::Release);
    {
        let mut store = lock(&host.inner().0.queue).unwrap();
        store.file.records[0].state = "completed".into();
    }
    assert_eq!(
        start_error(),
        "Saved job is complete; open its project in History/Review instead"
    );
    let checkpoint = output.with_extension("nvsf.json");
    {
        let mut store = lock(&host.inner().0.queue).unwrap();
        store.file.records[0].state = "interrupted".into();
        store.file.records[0].checkpoint = Some(checkpoint.clone());
    }
    assert_eq!(
        start_error(),
        "Saved checkpoint is missing; restore it before resuming. Queue/source/output remain unchanged"
    );
    lock(&host.inner().0.queue).unwrap().file.records[0].checkpoint = None;
    std::fs::write(&source, b"changed source").unwrap();
    assert_eq!(
        start_error(),
        "Queued source content changed; existing state preserved"
    );
    std::fs::write(&source, b"saved source bytes").unwrap();
    lock(&host.inner().0.queue).unwrap().file.records[0]
        .config
        .data_root = Some("different root".into());
    assert_eq!(
        start_error(),
        "Application data root changed; restore the original root before resuming this queue record"
    );
    lock(&host.inner().0.queue).unwrap().file.records[0].config = config.clone();
    let mut saved = project();
    saved.config = config;
    saved.source_hash = "d".repeat(64);
    nvsf_app::storage::save_project(&saved, &checkpoint).unwrap();
    let checkpoint_before = std::fs::read(&checkpoint).unwrap();
    assert_eq!(
        start_error(),
        "Checkpoint no longer matches queued identity/configuration"
    );
    assert_eq!(std::fs::read(checkpoint).unwrap(), checkpoint_before);
    assert_eq!(std::fs::read(source).unwrap(), b"saved source bytes");
    assert!(!output.exists());
    assert!(lock(&host.inner().0.job).unwrap().is_none());
    let persisted: serde_json::Value = serde_json::from_slice(
        &std::fs::read(host.inner().0.paths.root.join("desktop-queue.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(persisted["records"][0]["state"], "interrupted");
    assert_eq!(
        persisted["records"][0]["source_hash"],
        nvsf_app::storage::hash_file(&directory.path().join("saved source.mp4")).unwrap()
    );
}

#[test]
fn review_commands_reject_invalid_identity_without_loading_native_resources() {
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("source.mp4");
    std::fs::write(&source, b"original source").unwrap();
    lock(&host.inner().0.sources)
        .unwrap()
        .insert("granted".into(), source.clone());
    let recognize = |cue_id, at_ms| {
        tauri::async_runtime::block_on(recognition::recognize_cue(
            host.clone(),
            "granted".into(),
            cue_id,
            "en".into(),
            Rect::default(),
            at_ms,
            None,
        ))
        .err()
        .unwrap()
    };
    assert_eq!(recognize(1, 0), "No review project is open");
    *lock(&host.inner().0.project).unwrap() = Some(project());
    let before =
        serde_json::to_vec(&files::current_project(host.clone()).unwrap().unwrap()).unwrap();
    assert_eq!(recognize(0, 0), "Invalid cue or preview timestamp");
    assert_eq!(
        recognize(99, 500),
        "Cue no longer exists in the review project"
    );
    assert_eq!(
        recognize(1, 1000),
        "Cue preview time is outside the selected cue interval"
    );
    assert_eq!(
        recognize(1, 360_000_000_000),
        "Invalid cue or preview timestamp"
    );
    assert_eq!(
        recognize(1, 10_000),
        "Cue preview time is outside the source duration"
    );
    assert_eq!(
        recognize(1, 0),
        "Linked source does not match the review project's fingerprint"
    );
    tauri::async_runtime::block_on(async {
        assert_eq!(
            visual_retry::propose_visual_retry(
                host.clone(),
                "granted".into(),
                0,
                0,
                Rect::default(),
                true,
                None
            )
            .await
            .err()
            .unwrap(),
            "Invalid cue or preview timestamp"
        );
        assert_eq!(
            visual_retry::propose_visual_retry(
                host.clone(),
                "granted".into(),
                1,
                10_000,
                Rect::default(),
                true,
                None
            )
            .await
            .err()
            .unwrap(),
            "Cue preview time is outside the source duration"
        );
        assert_eq!(
            visual_retry::propose_visual_retry(
                host.clone(),
                "granted".into(),
                1,
                0,
                Rect::default(),
                true,
                None
            )
            .await
            .err()
            .unwrap(),
            "Linked video does not match the project's source fingerprint"
        );
    });
    assert!(!host.inner().0.model_busy.load(Ordering::Acquire));
    assert_eq!(
        serde_json::to_vec(&files::current_project(host.clone()).unwrap().unwrap()).unwrap(),
        before
    );
    assert_eq!(std::fs::read(source).unwrap(), b"original source");
    let cache = std::fs::read_dir(&host.inner().0.paths.cache).unwrap();
    assert_eq!(cache.count(), 0);
}

#[test]
fn native_file_grants_validate_identity_and_limits_before_publication() {
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("source 日本.mp4");
    std::fs::write(&source, b"original source").unwrap();
    let canonical = source.canonicalize().unwrap();
    let fingerprint = nvsf_app::storage::hash_file(&source).unwrap();
    let probe = |path: &std::path::Path| {
        assert_eq!(path, canonical);
        Ok(project().media)
    };
    let grant = |path: &std::path::Path, hash| {
        files::grant_source_with(host.inner(), path, hash, |_| panic!("unexpected probe"))
    };
    assert!(grant(directory.path(), None).is_err());
    assert!(grant(&directory.path().join("missing"), None).is_err());
    assert_eq!(
        grant(&source, Some("wrong")).err().unwrap(),
        "Selected video does not match the project's source fingerprint"
    );
    let probe_error =
        files::grant_source_with(host.inner(), &source, None, |_| Err("probe failed".into()));
    assert_eq!(probe_error.err().unwrap(), "probe failed");
    assert!(lock(&host.inner().0.sources).unwrap().is_empty());
    host.inner().0.closing.store(true, Ordering::Release);
    assert!(files::grant_source_with(host.inner(), &source, None, |_| panic!("closing")).is_err());
    host.inner().0.closing.store(false, Ordering::Release);
    let admitted =
        files::grant_source_with(host.inner(), &source, Some(&fingerprint), probe).unwrap();
    assert_eq!(admitted.fingerprint, fingerprint);
    assert_eq!(admitted.name, "source 日本.mp4");
    assert_eq!(host.source(&admitted.token).unwrap(), canonical);
    {
        let mut sources = lock(&host.inner().0.sources).unwrap();
        sources.extend((0..1023).map(|i| (format!("filled-{i}"), canonical.clone())));
        assert_eq!(sources.len(), 1024);
    }
    assert_eq!(
        files::grant_source_with(host.inner(), &source, None, probe)
            .err()
            .unwrap(),
        "Source limit reached; restart the workspace to release old grants"
    );
    assert_eq!(lock(&host.inner().0.sources).unwrap().len(), 1024);
    let output = directory.path().join("output 日本.SRT");
    std::fs::write(&output, b"existing subtitles").unwrap();
    assert_eq!(
        files::grant_output(host.inner(), &source).err().unwrap(),
        "Choose a destination ending in .srt"
    );
    assert!(files::grant_output(host.inner(), &directory.path().join("missing/out.srt")).is_err());
    assert!(lock(&host.inner().0.destinations).unwrap().is_empty());
    let destination = files::grant_output(host.inner(), &output).unwrap();
    assert_eq!(destination.name, "output 日本.SRT");
    assert_eq!(
        host.destination(&destination.token).unwrap(),
        output.canonicalize().unwrap()
    );
    {
        let mut destinations = lock(&host.inner().0.destinations).unwrap();
        destinations.extend((0..255).map(|i| (format!("filled-{i}"), output.clone())));
        assert_eq!(destinations.len(), 256);
    }
    assert_eq!(
        files::grant_output(host.inner(), &output).err().unwrap(),
        "Output grant limit reached; restart the workspace"
    );
    assert_eq!(lock(&host.inner().0.destinations).unwrap().len(), 256);
    assert_eq!(std::fs::read(&source).unwrap(), b"original source");
    assert_eq!(std::fs::read(&output).unwrap(), b"existing subtitles");
}

#[test]
fn review_save_and_export_preserve_files_without_overwrite_confirmation() {
    let (directory, _app) = workspace();
    let mut corrected = project();
    corrected.cues[0].text = "Corrected فارسی 日本".into();
    corrected.cues[0].edited = true;
    let original = serde_json::to_vec(&corrected).unwrap();
    let saved = directory.path().join("saved review.json");
    std::fs::write(&saved, b"existing review").unwrap();
    let save = |decision: crate::state::Result<bool>| {
        files::save_project_to(&corrected, &saved, || decision)
    };
    assert!(save(Ok(false)).unwrap().is_none());
    assert_eq!(std::fs::read(&saved).unwrap(), b"existing review");
    assert_eq!(
        save(Err("confirmation failed".into())).unwrap_err(),
        "confirmation failed"
    );
    assert_eq!(std::fs::read(&saved).unwrap(), b"existing review");
    assert_eq!(
        save(Ok(true)).unwrap().as_deref(),
        Some("saved review.json")
    );
    let reopened = nvsf_app::storage::load_project(&saved).unwrap();
    assert_eq!(reopened.cues, corrected.cues);
    let missing = directory.path().join("missing/review.json");
    assert!(files::save_project_to(&corrected, &missing, || Ok(true)).is_err());
    assert!(!missing.exists());
    let exported = directory.path().join("corrected.srt");
    std::fs::write(&exported, b"existing subtitles").unwrap();
    assert!(
        files::export_project_to(&corrected, &exported, "srt", true, true, || Ok(false))
            .unwrap()
            .is_none()
    );
    assert_eq!(std::fs::read(&exported).unwrap(), b"existing subtitles");
    assert!(
        files::export_project_to(&corrected, &exported, "invalid", false, false, || Ok(true))
            .is_err()
    );
    assert_eq!(std::fs::read(&exported).unwrap(), b"existing subtitles");
    assert_eq!(
        files::export_project_to(&corrected, &exported, "srt", true, true, || Ok(true))
            .unwrap()
            .as_deref(),
        Some("corrected.srt")
    );
    assert_eq!(
        std::fs::read(&exported).unwrap(),
        "\u{feff}1\r\n00:00:00,000 --> 00:00:01,000\r\nCorrected فارسی 日本\r\n\r\n".as_bytes()
    );
    assert!(
        files::export_project_to(&corrected, &missing, "srt", false, false, || Ok(true)).is_err()
    );
    assert_eq!(serde_json::to_vec(&corrected).unwrap(), original);
}

#[test]
fn review_save_cannot_replace_the_source_video() {
    let (directory, _app) = workspace();
    let source = directory.path().join("source 日本.mp4");
    std::fs::write(&source, b"original source media").unwrap();
    let mut corrected = project();
    corrected.config.input = source.to_str().unwrap().into();
    corrected.cues[0].text = "Saved correction فارسی".into();
    let error = files::save_project_to(&corrected, &source, || {
        panic!("source-media replacement must be rejected before overwrite confirmation")
    })
    .unwrap_err();
    assert!(error.contains("Destination resolves to source media"));
    assert_eq!(std::fs::read(&source).unwrap(), b"original source media");
    let destination = directory.path().join("safe-review.json");
    files::save_project_to(&corrected, &destination, || Ok(true)).unwrap();
    assert_eq!(
        nvsf_app::storage::load_project(&destination).unwrap().cues,
        corrected.cues
    );
    assert_eq!(std::fs::read(&source).unwrap(), b"original source media");
}

#[test]
fn review_save_retains_its_admitted_directory_during_overwrite_confirmation() {
    let (directory, _app) = workspace();
    let selected = directory.path().join("selected");
    let media = directory.path().join("media");
    let admitted = directory.path().join("admitted");
    std::fs::create_dir(&selected).unwrap();
    std::fs::create_dir(&media).unwrap();
    let source = media.join("original.mp4");
    let destination = selected.join("original.mp4");
    std::fs::write(&source, b"original source media").unwrap();
    std::fs::write(&destination, b"previous review").unwrap();
    let mut corrected = project();
    corrected.config.input = source.to_string_lossy().into_owned();
    corrected.source_hash = nvsf_app::storage::hash_file(&source).unwrap();
    files::save_project_to(&corrected, &destination, || {
        std::fs::rename(&selected, &admitted).unwrap();
        std::fs::rename(&media, &selected).unwrap();
        Ok(true)
    })
    .unwrap();
    assert_eq!(
        std::fs::read(&destination).unwrap(),
        b"original source media"
    );
    assert_eq!(
        nvsf_app::storage::load_project(&admitted.join("original.mp4"))
            .unwrap()
            .cues,
        corrected.cues
    );
}

#[test]
fn review_save_requires_bound_confirmation_after_ancestor_substitution() {
    for confirmation_error in [false, true] {
        let (directory, _app) = workspace();
        let selected = directory.path().join("selected");
        let admitted = directory.path().join("admitted");
        std::fs::create_dir(&selected).unwrap();
        let destination = selected.join("review.json");
        std::fs::write(&destination, b"previous corrections").unwrap();
        let prepared = nvsf_app::storage::AtomicOutput::for_confirmation(&destination).unwrap();
        assert!(prepared.1);
        // Move the bound directory before the overwrite decision, leaving the displayed path absent.
        std::fs::rename(&selected, &admitted).unwrap();
        std::fs::create_dir(&selected).unwrap();
        assert!(!destination.exists());
        let mut prompted = false;
        let confirm = || {
            prompted = true;
            if confirmation_error {
                return Err("confirmation failed after directory move".into());
            }
            Ok(false)
        };
        let result = files::save_prepared_project(
            &project(),
            &destination,
            prepared,
            confirm,
            files::write_project,
        );
        assert!(
            prompted,
            "The retained existing entry requires explicit consent"
        );
        let expected = if confirmation_error {
            Err("confirmation failed after directory move".into())
        } else {
            Ok(None)
        };
        assert_eq!(result, expected);
        let bytes = std::fs::read(admitted.join("review.json")).unwrap();
        assert_eq!(bytes, b"previous corrections");
        assert!(!destination.exists());
        assert_eq!(std::fs::read_dir(&selected).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(&admitted).unwrap().count(), 1);
    }
}

#[test]
fn model_file_actions_preserve_installed_bytes_on_denial_cancel_and_invalid_import() {
    use crate::model_manager;
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("candidate 日本.onnx");
    let installed = host.inner().0.paths.models.join("det.onnx");
    std::fs::write(&source, b"invalid candidate").unwrap();
    std::fs::write(&installed, b"preserved model").unwrap();
    assert!(
        model_manager::import_model_from(host.inner(), "det", directory.path(), || panic!(
            "directory must be rejected"
        ))
        .is_err()
    );
    assert!(
        model_manager::import_model_from(host.inner(), "det", &source, || false)
            .unwrap()
            .is_none()
    );
    host.inner().0.model_cancel.store(true, Ordering::Release);
    assert_eq!(
        model_manager::import_model_from(host.inner(), "det", &source, || true).unwrap_err(),
        "Model import cancelled before activation"
    );
    let destination = directory.path().join("export.onnx");
    assert_eq!(
        model_manager::export_model_to(host.inner(), "det", &destination).unwrap_err(),
        "Model export cancelled"
    );
    host.inner().0.model_cancel.store(false, Ordering::Release);
    assert!(
        model_manager::import_model_from(host.inner(), "det", &source, || true)
            .unwrap_err()
            .contains("Import checksum mismatch")
    );
    assert!(model_manager::export_model_to(host.inner(), "det", &destination).is_err());
    assert_eq!(std::fs::read(&installed).unwrap(), b"preserved model");
    assert_eq!(std::fs::read(&source).unwrap(), b"invalid candidate");
    assert!(!destination.exists());
}

#[test]
fn denied_resource_commands_do_not_start_network_or_native_inference() {
    let (_directory, app) = workspace();
    let host = app.state::<Host>();
    tauri::async_runtime::block_on(async {
        let repair = runtime_manager::repair_runtimes(host.clone(), false).await;
        assert!(repair.unwrap_err().contains("approval"));
        for (language, consent) in [("fra", false), ("../eng", true)] {
            let install =
                language_manager::install_language(host.clone(), language.into(), consent);
            assert!(install.await.is_err());
        }
        let install = visual_retry::install_visual_retry(host.clone(), false).await;
        assert!(install.is_err());
        let regions = recognition::suggest_regions(
            host.clone(),
            "missing".into(),
            "invalid-language".into(),
            None,
        )
        .await;
        assert_eq!(
            regions.err().unwrap(),
            "Choose a language from the official catalog"
        );
        let invalid = Rect {
            x: -1.0,
            ..Rect::default()
        };
        let cue = recognition::recognize_cue(
            host.clone(),
            "missing".into(),
            1,
            "en".into(),
            invalid,
            0,
            None,
        )
        .await;
        assert_eq!(
            cue.err().unwrap(),
            "Invalid input: region must be finite, nonempty and inside the image"
        );
    });
    assert!(!host.inner().0.model_busy.load(Ordering::Acquire));
    let cache = std::fs::read_dir(&host.inner().0.paths.cache).unwrap();
    assert_eq!(cache.count(), 0);
    let status = updates::set_update_checks(host.clone(), false).unwrap();
    assert!(!status.enabled);
    let preferences = nvsf_app::updates::preferences(&host.inner().0.paths).unwrap();
    assert!(!preferences.enabled);
    updates::cancel_update(host.clone());
    crate::set_unsaved(host.clone(), true, None).unwrap();
    assert!(host.inner().0.unsaved.load(Ordering::Acquire));
    assert!(host.review_dirty());
    crate::set_unsaved(host.clone(), true, Some(false)).unwrap();
    assert!(host.inner().0.unsaved.load(Ordering::Acquire));
    assert!(!host.review_dirty());
    crate::set_unsaved(host.clone(), false, None).unwrap();
    assert!(!host.inner().0.unsaved.load(Ordering::Acquire));
}
