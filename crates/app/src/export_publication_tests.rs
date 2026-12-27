use super::{export_project_checked_with_mode, region_export_filename};
use nvsf_core::{Cue, ExportMode, ExtractConfig, MediaInfo, Project, Rect};

#[test]
fn all_track_publications_keep_the_primary_directory_after_an_admission_callback_swap() {
    let directory = tempfile::tempdir().unwrap();
    let selected = directory.path().join("selected");
    let media = directory.path().join("media");
    let admitted = directory.path().join("admitted");
    std::fs::create_dir(&selected).unwrap();
    std::fs::create_dir(&media).unwrap();
    let source = media.join("original.srt");
    std::fs::write(&source, b"original media").unwrap();
    let output = selected.join("original.srt");
    let project = Project {
        schema: 1,
        source_hash: crate::storage::hash_file(&source).unwrap(),
        config_hash: "b".repeat(64),
        model_hash: "c".repeat(64),
        config: ExtractConfig {
            input: source.to_string_lossy().into_owned(),
            output: output.to_string_lossy().into_owned(),
            ..ExtractConfig::default()
        },
        media: MediaInfo {
            width: 640,
            height: 360,
            duration_ms: Some(1000),
            codec: "ffv1".into(),
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
            fps: None,
        },
        cues: vec![
            Cue::new(1, 0, 0, 1000, "English".into()).unwrap(),
            Cue::new(2, 1, 0, 1000, "日本語".into()).unwrap(),
        ],
        processed_ms: 1000,
        active_appearances: vec![],
        guides: Vec::new(),
        completed: true,
        warnings: vec![],
    };
    let mut admitted_count = 0;
    export_project_checked_with_mode(
        &project,
        &output,
        "srt",
        true,
        false,
        false,
        ExportMode::Both,
        |_| {
            if admitted_count == 0 {
                // Later track admission must use the first writer's directory handle too.
                std::fs::rename(&selected, &admitted)?;
                std::fs::rename(&media, &selected)?;
            }
            admitted_count += 1;
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(admitted_count, 3);
    assert_eq!(
        std::fs::read(selected.join("original.srt")).unwrap(),
        b"original media"
    );
    assert_eq!(std::fs::read_dir(&selected).unwrap().count(), 1);
    assert!(
        std::fs::read_to_string(admitted.join("original.srt"))
            .unwrap()
            .contains("English")
    );
    assert!(
        std::fs::read_to_string(admitted.join("original_R1_full.srt"))
            .unwrap()
            .contains("English")
    );
    assert!(
        std::fs::read_to_string(admitted.join("original_R2_full.srt"))
            .unwrap()
            .contains("日本語")
    );
    assert_eq!(std::fs::read_dir(&admitted).unwrap().count(), 3);
}

#[test]
fn region_export_filename_uses_time_window_or_full() {
    let mut project = Project {
        schema: 1,
        source_hash: "a".repeat(64),
        config_hash: "b".repeat(64),
        model_hash: "c".repeat(64),
        config: ExtractConfig {
            regions: vec![
                Rect {
                    x: 0.0,
                    y: 0.7,
                    width: 1.0,
                    height: 0.3,
                    start_ms: Some(120_000),
                    end_ms: Some(130_000),
                },
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 0.2,
                    start_ms: None,
                    end_ms: None,
                },
            ],
            ..ExtractConfig::default()
        },
        media: MediaInfo {
            width: 640,
            height: 360,
            duration_ms: Some(600_000),
            codec: "h264".into(),
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
            fps: Some(25.0),
        },
        cues: vec![],
        processed_ms: 0,
        active_appearances: vec![],
        guides: Vec::new(),
        completed: true,
        warnings: vec![],
    };
    assert_eq!(
        region_export_filename("movie", "srt", 0, &project),
        "movie_R1_00-02-00_00-02-10.srt"
    );
    assert_eq!(
        region_export_filename("movie", "srt", 1, &project),
        "movie_R2_full.srt"
    );
    project.config.regions[0].end_ms = None;
    assert_eq!(
        region_export_filename("movie", "vtt", 0, &project),
        "movie_R1_00-02-00_00-10-00.vtt"
    );
}
