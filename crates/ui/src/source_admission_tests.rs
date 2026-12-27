use crate::{
    ipc::{Destination, Source, Started},
    state::Ui,
};
use leptos::prelude::*;
use nvsf_core::{ExtractConfig, MediaInfo, Project, Rect, TimelineSegment};

fn source(token: &str, fingerprint: &str) -> Source {
    Source {
        token: token.into(),
        name: format!("{fingerprint}.mp4"),
        fingerprint: fingerprint.into(),
        media: MediaInfo {
            width: 1280,
            height: 720,
            duration_ms: Some(4000),
            codec: "h264".into(),
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
            fps: None,
        },
    }
}

fn project(fingerprint: &str) -> Project {
    Project {
        schema: 1,
        source_hash: fingerprint.into(),
        config_hash: "config".into(),
        model_hash: "model".into(),
        config: ExtractConfig::default(),
        media: source("grant", fingerprint).media,
        cues: Vec::new(),
        processed_ms: 4000,
        active_appearances: Vec::new(),
        guides: Vec::new(),
        completed: true,
        warnings: Vec::new(),
    }
}

fn timed_config() -> ExtractConfig {
    ExtractConfig {
        input: "source.mp4".into(),
        output: "subtitles.srt".into(),
        data_root: Some("data".into()),
        language: "fa".into(),
        device: "cuda".into(),
        quality: "accurate".into(),
        regions: vec![Rect::new(0.1, 0.7, 0.8, 0.2).unwrap()],
        exclusions: vec![Rect::new(0.1, 0.7, 0.1, 0.1).unwrap()],
        start_ms: 50_000,
        end_ms: Some(60_000),
        timeline: vec![
            TimelineSegment {
                start_ms: 50_000,
                end_ms: 55_000,
                enabled: true,
                invert: true,
            },
            TimelineSegment {
                start_ms: 56_000,
                end_ms: 60_000,
                enabled: false,
                invert: false,
            },
        ],
        threads: 4,
        overwrite: true,
        normalize_persian: true,
        min_confidence: 0.8,
        gpu_required: true,
        accelerator_required: true,
        rotation_deg: 0.0,
    }
}

fn timed_source(token: &str, fingerprint: &str, duration_ms: u64) -> Source {
    let mut source = source(token, fingerprint);
    source.media.duration_ms = Some(duration_ms);
    source
}

#[test]
fn shorter_and_longer_raw_replacements_clear_timing_but_keep_reusable_ocr_settings() {
    for duration in [10_000, 120_000] {
        Owner::new().with(|| {
            let ui = Ui::new("dark".into());
            ui.admit_source(timed_source("grant-a", "video-a", 60_000), false);
            let original = timed_config();
            ui.config.set(original.clone());
            ui.time.set(52_000);
            let mut expected = original;
            expected.start_ms = 0;
            expected.end_ms = None;
            expected.timeline.clear();

            ui.admit_source(timed_source("grant-b", "video-b", duration), false);

            assert_eq!(ui.config.get_untracked(), expected);
            let source = ui.source.get_untracked().unwrap();
            assert_eq!(source.fingerprint, "video-b");
            assert_eq!(source.media.duration_ms, Some(duration));
            assert_eq!(ui.time.get_untracked(), 0);
        });
    }
}

#[test]
fn a_same_fingerprint_raw_regrant_keeps_timeline_and_global_range() {
    for from_saved_project in [false, true] {
        Owner::new().with(|| {
            let ui = Ui::new("dark".into());
            ui.admit_source(timed_source("old-grant", "video-a", 60_000), false);
            let config = timed_config();
            ui.config.set(config.clone());

            ui.admit_source(
                timed_source("new-grant", "video-a", 60_000),
                from_saved_project,
            );

            assert_eq!(ui.config.get_untracked(), config);
            assert_eq!(ui.source.get_untracked().unwrap().token, "new-grant");
        });
    }
}

#[test]
fn an_unbound_loaded_project_regrant_keeps_its_authored_timing() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        let mut loaded = project("video-a");
        loaded.config = timed_config();
        loaded.media.duration_ms = Some(60_000);
        let config = loaded.config.clone();
        ui.load(loaded);
        assert!(ui.source.get_untracked().is_none());

        ui.admit_source(timed_source("new-grant", "video-a", 60_000), true);

        assert_eq!(ui.config.get_untracked(), config);
        assert_eq!(ui.project.get_untracked().unwrap().config, config);
        assert_eq!(ui.source.get_untracked().unwrap().fingerprint, "video-a");
    });
}

#[test]
fn current_source_identity_wins_over_an_older_project_when_admitting_raw_video() {
    for incoming in ["video-a", "video-b"] {
        Owner::new().with(|| {
            let ui = Ui::new("dark".into());
            ui.admit_source(timed_source("current-a", "video-a", 60_000), false);
            ui.project.set(Some(project("video-b")));
            let mut expected = timed_config();
            ui.config.set(expected.clone());
            if incoming != "video-a" {
                expected.start_ms = 0;
                expected.end_ms = None;
                expected.timeline.clear();
            }

            ui.admit_source(timed_source("new-grant", incoming, 60_000), false);

            assert_eq!(ui.config.get_untracked(), expected);
            assert_eq!(ui.project.get_untracked().unwrap().source_hash, "video-b");
            assert_eq!(ui.source.get_untracked().unwrap().fingerprint, incoming);
        });
    }
}

#[test]
fn loading_another_project_replaces_the_timeline_and_source_binding_preserves_it() {
    for fingerprint in ["video-a", "video-b"] {
        Owner::new().with(|| {
            let ui = Ui::new("dark".into());
            ui.admit_source(timed_source("current-a", "video-a", 60_000), false);
            ui.config.set(timed_config());
            let mut loaded = project(fingerprint);
            loaded.config = ExtractConfig {
                start_ms: 500,
                end_ms: Some(2000),
                timeline: vec![TimelineSegment {
                    start_ms: 500,
                    end_ms: 2000,
                    enabled: true,
                    invert: false,
                }],
                ..timed_config()
            };
            let config = loaded.config.clone();

            ui.load(loaded);

            assert_eq!(ui.config.get_untracked(), config);
            assert_eq!(
                ui.source.with_untracked(Option::is_some),
                fingerprint == "video-a"
            );
            ui.replace_source(Some(source("project-grant", fingerprint)));
            assert_eq!(ui.config.get_untracked(), config);
        });
    }
}

#[test]
fn starting_queued_video_retires_the_previous_source_before_loading_its_review() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        ui.admit_video(source("grant-a", "video-a"), false);
        ui.preview_url.set("blob:video-a".into());
        ui.time.set(2300);
        ui.preview_busy.set(true);
        let a_generation = ui.preview_generation.get_untracked();

        let id = ui.accept_started_source(Started {
            id: "job-b".into(),
            source: source("grant-b", "video-b"),
            output: Destination {
                token: "output-b".into(),
                name: "b.srt".into(),
            },
        });
        assert_eq!(id, "job-b");
        assert_eq!(ui.source.get_untracked().unwrap().token, "grant-b");
        assert_eq!(ui.output.get_untracked().unwrap().token, "output-b");
        assert!(ui.preview_url.get_untracked().is_empty());
        assert_eq!(ui.time.get_untracked(), 0);
        assert_ne!(ui.preview_generation.get_untracked(), a_generation);
        assert!(
            ui.preview_busy.get_untracked(),
            "The outstanding decode retains ownership until completion"
        );

        ui.load(project("video-b"));
        assert_eq!(ui.route.get_untracked(), "Review");
        assert_eq!(ui.source.get_untracked().unwrap().fingerprint, "video-b");
        assert!(
            ui.preview_url.get_untracked().is_empty(),
            "Video A must never be presented as evidence for B"
        );
    });
}

#[test]
fn a_regranted_same_video_still_invalidates_the_old_request_generation() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        ui.admit_video(source("old-grant", "same-video"), false);
        ui.preview_url.set("blob:old-grant".into());
        let old_generation = ui.preview_generation.get_untracked();
        ui.admit_video(source("new-grant", "same-video"), false);
        assert_ne!(ui.preview_generation.get_untracked(), old_generation);
        assert_eq!(ui.source.get_untracked().unwrap().token, "new-grant");
        assert!(ui.preview_url.get_untracked().is_empty());
    });
}

#[test]
fn loading_an_unlinked_project_invalidates_inflight_source_work_and_position() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        ui.admit_video(source("grant-a", "video-a"), false);
        ui.preview_url.set("blob:a".into());
        ui.time.set(2300);
        ui.preview_busy.set(true);
        let old_generation = ui.preview_generation.get_untracked();
        ui.load(project("video-b"));
        assert!(ui.source.get_untracked().is_none());
        assert!(ui.preview_url.get_untracked().is_empty());
        assert_ne!(ui.preview_generation.get_untracked(), old_generation);
        assert_eq!(ui.time.get_untracked(), 0);
        assert!(ui.preview_busy.get_untracked());
    });
}

#[test]
fn loading_a_matching_project_preserves_its_current_valid_source_frame() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        ui.admit_video(source("grant-a", "video-a"), false);
        ui.preview_url.set("blob:a".into());
        ui.time.set(2300);
        let generation = ui.preview_generation.get_untracked();
        ui.load(project("video-a"));
        assert_eq!(ui.preview_url.get_untracked(), "blob:a");
        assert_eq!(ui.time.get_untracked(), 2300);
        assert_eq!(ui.preview_generation.get_untracked(), generation);
    });
}

#[test]
fn source_replacement_retires_each_owned_url_once_and_never_releases_busy_ownership() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        ui.preview_url.set("blob:a".into());
        ui.preview_busy.set(true);
        let mut retired = Vec::new();
        ui.replace_source_with(Some(source("b", "b")), |url| retired.push(url.to_owned()));
        ui.replace_source_with(None, |url| retired.push(url.to_owned()));
        assert_eq!(retired, ["blob:a"]);
        assert!(ui.preview_busy.get_untracked());
    });
}

#[test]
fn loading_an_incomplete_setup_project_routes_to_extract() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        let mut setup = project("video-setup");
        setup.completed = false;
        setup.processed_ms = 0;
        ui.load(setup);
        assert_eq!(ui.route.get_untracked(), "Extract");
    });
}
