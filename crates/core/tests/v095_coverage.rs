use nvsf_core::maintenance::Preferences;
use nvsf_core::{Cue, ExtractConfig, MediaInfo, Project, SavedGuide, export_txt};

#[test]
fn saved_guide_and_rotation_validation() {
    SavedGuide {
        horizontal: true,
        position: 0.5,
    }
    .validate()
    .expect("valid guide");
    assert!(
        SavedGuide {
            horizontal: false,
            position: 1.2,
        }
        .validate()
        .is_err()
    );
    assert!(
        SavedGuide {
            horizontal: true,
            position: f64::NAN,
        }
        .validate()
        .is_err()
    );

    let mut cfg = ExtractConfig {
        input: "a.mp4".into(),
        output: "b.srt".into(),
        rotation_deg: 90.0,
        ..ExtractConfig::default()
    };
    cfg.validate().expect("90 deg valid");
    cfg.rotation_deg = -180.0;
    cfg.validate().expect("-180 deg valid");
    cfg.rotation_deg = 200.0;
    assert!(cfg.validate().is_err());
    cfg.rotation_deg = f64::INFINITY;
    assert!(cfg.validate().is_err());

    let mut project = Project {
        schema: 1,
        source_hash: "0".repeat(64),
        config_hash: "0".repeat(64),
        model_hash: String::new(),
        config: ExtractConfig {
            input: "a.mp4".into(),
            ..ExtractConfig::default()
        },
        media: MediaInfo {
            width: 1280,
            height: 720,
            duration_ms: Some(10_000),
            codec: "h264".into(),
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
            fps: Some(25.0),
        },
        cues: Vec::new(),
        processed_ms: 0,
        active_appearances: Vec::new(),
        guides: vec![SavedGuide {
            horizontal: true,
            position: 0.85,
        }],
        completed: false,
        warnings: Vec::new(),
    };
    project.validate().expect("valid project with guide");
    project.guides = vec![
        SavedGuide {
            horizontal: true,
            position: 0.5
        };
        65
    ];
    assert!(project.validate().is_err());
}

#[test]
fn guide_color_preference_and_txt_export() {
    let mut prefs = Preferences::default();
    assert_eq!(prefs.guide_color, "#38bdf8");
    assert!(prefs.snap_to_guides);
    prefs.validate().expect("default prefs valid");
    prefs.guide_color = "#f43f5e".into();
    prefs.validate().expect("hex guide color valid");
    prefs.guide_color = "cyan".into();
    assert!(prefs.validate().is_err());

    let cues = vec![
        Cue::new(1, 0, 0, 1000, "First line".into()).expect("cue 1"),
        Cue::new(2, 0, 1200, 2200, "خط دوم فارسی".into()).expect("cue 2"),
    ];
    let txt = export_txt(&cues, false, false).expect("txt export");
    assert_eq!(txt, "First line\nخط دوم فارسی\n");
    let bom_crlf = export_txt(&cues, true, true).expect("txt bom crlf");
    assert!(bom_crlf.starts_with('\u{feff}'));
    assert!(bom_crlf.contains("\r\n"));
}
