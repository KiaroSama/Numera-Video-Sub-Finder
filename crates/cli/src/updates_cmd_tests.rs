use super::*;
use std::io::Cursor;

fn temp_paths() -> (tempfile::TempDir, Paths) {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = Paths::new(Some(dir.path())).expect("paths");
    (dir, paths)
}

fn sample_offer(token: &str, downloaded: Option<PathBuf>) -> CachedOffer {
    CachedOffer {
        schema: 1,
        token: token.into(),
        version: "0.5.0".into(),
        notes: "Test release notes".into(),
        target: "linux-x86_64-appimage".into(),
        artifact: updates::Artifact {
            url: "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.5.0/app.AppImage".into(),
            signature: "invalid-sig".into(),
            sha256: "a".repeat(64),
            bytes: 16,
        },
        checked_at: now_secs(),
        downloaded_path: downloaded,
    }
}

#[test]
fn preferences_round_trip_and_updates_config_share_store() {
    let (_dir, paths) = temp_paths();
    let initial = updates::preferences(&paths).expect("default prefs");
    assert!(initial.enabled);
    assert_eq!(initial.schema, 1);

    run_preferences(&paths, PreferencesCommand::Get).expect("get prefs");
    assert!(
        run_preferences(
            &paths,
            PreferencesCommand::Set {
                update_checks: None,
                reset_last_attempt: false,
                theme: None,
                surface: None,
                palette: None,
                accent: None,
                font_size: None,
                snap_to_guides: None,
                guide_color: None,
                timeline_follow_cti: None,
                start_maximized: None,
                projects_dir: None,
                temp_dir: None,
                cache_dir: None,
                exports_dir: None,
                gpu_decode: None,
                prefer_high_performance_gpu: None,
                custom_bg: None,
                custom_surface: None,
                custom_text: None,
                custom_accent: None,
            },
        )
        .is_err()
    );

    run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: Some(false),
            reset_last_attempt: true,
            theme: None,
            surface: None,
            palette: None,
            accent: None,
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    )
    .expect("disable via preferences");
    assert!(!updates::preferences(&paths).expect("reloaded").enabled);

    run_updates(
        &paths,
        UpdatesCommand::Config { enabled: true },
        &Control::default(),
    )
    .expect("enable via updates config");
    assert!(updates::preferences(&paths).expect("reloaded 2").enabled);

    drop(_dir);
}

#[test]
fn updates_download_and_format_validation_fail_closed() {
    let (_dir, paths) = temp_paths();
    for valid in ["portable", "msi", "appimage", "deb", "rpm"] {
        validate_format(valid).expect("valid format");
    }
    assert!(validate_format("nsis").is_err());
    assert!(validate_format("dmg").is_err());

    let err = run_updates(
        &paths,
        UpdatesCommand::Download {
            token: "tok".into(),
            consent: false,
            output: None,
            overwrite: false,
        },
        &Control::default(),
    )
    .expect_err("must require consent");
    assert!(matches!(err, AppError::InvalidConfig(_)));

    // Missing cached offer on consented download fails cleanly.
    assert!(
        run_updates(
            &paths,
            UpdatesCommand::Download {
                token: "missing".into(),
                consent: true,
                output: None,
                overwrite: false,
            },
            &Control::default(),
        )
        .is_err()
    );

    let offer = sample_offer("tok-1", None);
    save_cached_offer(&paths, &offer).expect("save offer");
    let loaded = load_cached_offer(&paths)
        .expect("load offer")
        .expect("some");
    assert_eq!(loaded.token, "tok-1");
    run_updates(
        &paths,
        UpdatesCommand::Status {
            format: "portable".into(),
        },
        &Control::default(),
    )
    .expect("status with offer");

    // Wrong token fails closed.
    assert!(
        run_updates(
            &paths,
            UpdatesCommand::Download {
                token: "wrong-token".into(),
                consent: true,
                output: None,
                overwrite: false,
            },
            &Control::default(),
        )
        .is_err()
    );

    // Cancelled check fails closed before network.
    let cancel = Control::default();
    cancel.cancel.store(true, Ordering::Release);
    assert!(matches!(
        run_updates(
            &paths,
            UpdatesCommand::Check {
                format: "portable".into(),
            },
            &cancel,
        ),
        Err(AppError::Cancelled)
    ));

    // Invalid cached schema fails closed.
    let mut bad = offer.clone();
    bad.schema = 99;
    save_cached_offer(&paths, &bad).expect("write bad schema");
    assert!(load_cached_offer(&paths).is_err());
    clear_cached_offer(&paths);
    assert!(
        load_cached_offer(&paths)
            .expect("none after clear")
            .is_none()
    );

    drop(_dir);
}

#[test]
fn updates_verify_and_bounded_reader_enforce_integrity_and_limits() {
    let (_dir, paths) = temp_paths();
    let control = Control::default();

    let mut cur = Cursor::new(b"hello world".to_vec());
    let data = read_bounded_response(&mut cur, 32, &control).expect("within limit");
    assert_eq!(data, b"hello world");

    let mut big = Cursor::new(vec![b'x'; 64]);
    assert!(read_bounded_response(&mut big, 16, &control).is_err());

    let cancelled = Control::default();
    cancelled.cancel.store(true, Ordering::Release);
    let mut cur2 = Cursor::new(b"abc".to_vec());
    assert!(matches!(
        read_bounded_response(&mut cur2, 16, &cancelled),
        Err(AppError::Cancelled)
    ));

    // Missing token/file args fail with InvalidConfig.
    assert!(verify_update(&paths, None, None, None, None, None, None).is_err());
    let payload = paths.cache.join("sample.bin");
    std::fs::write(&payload, b"payload-bytes").expect("write payload");
    assert!(
        verify_update(
            &paths,
            None,
            Some(&payload),
            None,
            Some("0.5.0"),
            None,
            None
        )
        .is_err()
    );
    assert!(verify_update(&paths, None, Some(&payload), Some("sig"), None, None, None).is_err());
    // SHA-256 mismatch rejects tampered payload before signature acceptance.
    let err = verify_update(
        &paths,
        None,
        Some(&payload),
        Some("sig"),
        Some("0.5.0"),
        Some(&"0".repeat(64)),
        Some("linux-x86_64-appimage"),
    )
    .expect_err("hash mismatch must fail");
    assert!(err.to_string().contains("SHA-256"));

    // Cached offer without downloaded file fails cleanly; with wrong token fails cleanly.
    let offer = sample_offer("tok-v", None);
    save_cached_offer(&paths, &offer).expect("save offer");
    assert!(verify_update(&paths, Some("other"), None, None, None, None, None).is_err());
    assert!(verify_update(&paths, Some("tok-v"), None, None, None, None, None).is_err());

    drop(_dir);
}

#[test]
fn check_updates_respects_cancel_and_download_refuses_existing_destination() {
    let (_dir, paths) = temp_paths();
    let cancelled = Control::default();
    cancelled.cancel.store(true, Ordering::Release);
    let err = check_updates(&paths, "portable", &cancelled).expect_err("must cancel");
    assert!(matches!(err, AppError::Cancelled));

    let offer = sample_offer("tok-exists", None);
    save_cached_offer(&paths, &offer).expect("save offer");
    let existing = paths.root.join("existing.AppImage");
    std::fs::write(&existing, b"keep-me").expect("write existing");
    let control = Control::default();
    let err = download_update(&paths, "tok-exists", true, Some(&existing), false, &control)
        .expect_err("existing destination must fail without overwrite");
    assert!(err.to_string().contains("overwrite"));

    drop(_dir);
}

#[test]
fn preferences_set_reset_and_validation_cover_v092_fields() {
    let (_dir, paths) = temp_paths();
    let proj_dir = paths.root.join("p");
    let temp_dir = paths.root.join("t");
    let cache_dir = paths.root.join("c");
    let exports_dir = paths.root.join("e");

    run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: Some(false),
            reset_last_attempt: false,
            theme: Some("dark".into()),
            surface: Some("medium-gray".into()),
            palette: Some("nord".into()),
            accent: Some("blue".into()),
            font_size: Some(15),
            snap_to_guides: Some(false),
            guide_color: None,
            timeline_follow_cti: Some(false),
            start_maximized: Some(false),
            projects_dir: Some(proj_dir.to_string_lossy().into_owned()),
            temp_dir: Some(temp_dir.to_string_lossy().into_owned()),
            cache_dir: Some(cache_dir.to_string_lossy().into_owned()),
            exports_dir: Some(exports_dir.to_string_lossy().into_owned()),
            gpu_decode: Some(false),
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    )
    .expect("set v0.9.2 prefs");

    let saved = updates::preferences(&paths).expect("reload v0.9.2 prefs");
    assert!(!saved.enabled);
    assert_eq!(saved.accent, "blue");
    assert!(!saved.gpu_decode);
    assert_eq!(
        saved.projects_dir.as_deref(),
        Some(proj_dir.to_string_lossy().as_ref())
    );
    assert_eq!(
        saved.temp_dir.as_deref(),
        Some(temp_dir.to_string_lossy().as_ref())
    );
    assert_eq!(
        saved.cache_dir.as_deref(),
        Some(cache_dir.to_string_lossy().as_ref())
    );
    assert_eq!(
        saved.exports_dir.as_deref(),
        Some(exports_dir.to_string_lossy().as_ref())
    );

    // Whitespace-only values clear directory overrides.
    run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: None,
            palette: None,
            accent: None,
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: Some("   ".into()),
            temp_dir: Some("   ".into()),
            cache_dir: Some("   ".into()),
            exports_dir: Some("   ".into()),
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    )
    .expect("clear overrides");
    let cleared = updates::preferences(&paths).expect("reload cleared");
    assert!(cleared.projects_dir.is_none());
    assert!(cleared.temp_dir.is_none());
    assert!(cleared.cache_dir.is_none());
    assert!(cleared.exports_dir.is_none());

    // Invalid accent fails closed.
    let err = run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: None,
            palette: None,
            accent: Some("neon".into()),
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    )
    .expect_err("invalid accent must fail");
    assert!(matches!(err, AppError::InvalidConfig(_)));

    // Reset restores defaults without losing update check choice.
    run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: None,
            palette: None,
            accent: Some("blue".into()),
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: Some(proj_dir.to_string_lossy().into_owned()),
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: Some(false),
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    )
    .expect("re-apply custom");
    run_preferences(&paths, PreferencesCommand::Reset).expect("reset prefs");
    let reset = updates::preferences(&paths).expect("reload reset");
    assert_eq!(reset.theme, "dark");
    assert_eq!(reset.surface, "dark");
    assert_eq!(reset.palette, "graphite");
    assert_eq!(reset.accent, "crimson");
    assert_eq!(reset.font_size, 14);
    assert!(reset.snap_to_guides);
    assert!(reset.timeline_follow_cti);
    assert!(reset.start_maximized);
    assert!(reset.gpu_decode);
    assert!(reset.projects_dir.is_none());
    assert!(reset.temp_dir.is_none());
    assert!(reset.cache_dir.is_none());
    assert!(reset.exports_dir.is_none());

    // Invalid surface, palette, and font_size fail closed.
    let bad_surface = run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: Some("glass".into()),
            palette: None,
            accent: None,
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    );
    assert!(matches!(bad_surface, Err(AppError::InvalidConfig(_))));
    let bad_font = run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: None,
            palette: None,
            accent: None,
            font_size: Some(9),
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: None,
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    );
    assert!(matches!(bad_font, Err(AppError::InvalidConfig(_))));

    let catalog = nvsf_app::languages::catalog(&paths);
    assert_eq!(catalog.len(), 160);
    assert!(catalog.windows(2).all(|w| {
        (w[0].name.to_ascii_lowercase(), &w[0].code) <= (w[1].name.to_ascii_lowercase(), &w[1].code)
    }));
    assert!(
        catalog
            .iter()
            .all(|l| !l.iso_code.is_empty() && !l.name.is_empty())
    );

    drop(_dir);
}

#[test]
fn preferences_set_custom_palette_round_trips() {
    let (_dir, paths) = temp_paths();
    run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: None,
            palette: Some("custom".into()),
            accent: Some("custom".into()),
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: Some("#111216".into()),
            custom_surface: Some("#1b1d24".into()),
            custom_text: Some("#f0f2f5".into()),
            custom_accent: Some("#3b82f6".into()),
        },
    )
    .expect("set custom palette");

    let saved = updates::preferences(&paths).expect("reload custom prefs");
    assert_eq!(saved.palette, "custom");
    assert_eq!(saved.accent, "custom");
    let custom = saved.custom_palette.expect("custom palette saved");
    assert_eq!(custom.bg, "#111216");
    assert_eq!(custom.surface, "#1b1d24");
    assert_eq!(custom.text, "#f0f2f5");
    assert_eq!(custom.accent, "#3b82f6");

    let invalid = run_preferences(
        &paths,
        PreferencesCommand::Set {
            update_checks: None,
            reset_last_attempt: false,
            theme: None,
            surface: None,
            palette: None,
            accent: None,
            font_size: None,
            snap_to_guides: None,
            guide_color: None,
            timeline_follow_cti: None,
            start_maximized: None,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: None,
            prefer_high_performance_gpu: None,
            custom_bg: Some("not-hex".into()),
            custom_surface: None,
            custom_text: None,
            custom_accent: None,
        },
    );
    assert!(matches!(invalid, Err(AppError::InvalidConfig(_))));

    drop(_dir);
}
