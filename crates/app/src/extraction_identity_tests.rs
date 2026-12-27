use super::SourceIdentity;
use nvsf_core::{ExtractConfig, MediaInfo, Project};
use sha2::{Digest, Sha256};

fn digest(config: &ExtractConfig) -> String {
    Sha256::digest(serde_json::to_vec(config).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn legacy(config: ExtractConfig) -> Project {
    Project {
        schema: 1,
        source_hash: "known source identity".into(),
        config_hash: digest(&config),
        model_hash: "known model identity".into(),
        config,
        media: MediaInfo {
            width: 640,
            height: 360,
            duration_ms: Some(1_000),
            codec: "fixture".into(),
            time_base_num: 1,
            time_base_den: 1_000,
            subtitle_streams: 0,
            rotation: 0,
            fps: None,
        },
        cues: vec![],
        processed_ms: 0,
        active_appearances: vec![],
        guides: Vec::new(),
        completed: false,
        warnings: vec![],
    }
}

#[test]
fn source_is_canonical_before_hashing_and_legacy_resume_migrates_both_fields() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("video.mp4");
    std::fs::write(&source, b"source").unwrap();
    let source = source.canonicalize().unwrap();
    let config = ExtractConfig {
        input: "original-directory/video.mp4".into(),
        output: "subtitles.srt".into(),
        ..Default::default()
    };
    let mut saved = legacy(config.clone());
    let original_hash = saved.config_hash.clone();
    let bound = SourceIdentity::bind(config, &source).unwrap();
    assert_eq!(std::path::Path::new(&bound.config.input), source);
    assert_eq!(bound.hash, digest(&bound.config));
    assert_ne!(bound.hash, original_hash);
    bound
        .admit(&mut saved, "known source identity", "known model identity")
        .unwrap();
    assert_eq!(saved.config.input, bound.config.input);
    assert_eq!(saved.config_hash, digest(&saved.config));
    let resumed = SourceIdentity::bind(saved.config.clone(), &source).unwrap();
    resumed
        .admit(&mut saved, "known source identity", "known model identity")
        .unwrap();
}

#[test]
fn legacy_hash_migration_still_requires_exact_source_models_and_configuration() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("video.mp4");
    let config = ExtractConfig {
        input: "video.mp4".into(),
        output: "subtitles.srt".into(),
        ..Default::default()
    };
    let bound = SourceIdentity::bind(config.clone(), &source).unwrap();
    for changed in ["source", "model", "config"] {
        let mut saved = legacy(config.clone());
        match changed {
            "source" => saved.source_hash = "changed source".into(),
            "model" => saved.model_hash = "changed model".into(),
            _ => saved.config_hash = "unrelated configuration hash".into(),
        }
        let previous = serde_json::to_vec(&saved).unwrap();
        assert!(
            bound
                .admit(&mut saved, "known source identity", "known model identity")
                .is_err()
        );
        assert_eq!(serde_json::to_vec(&saved).unwrap(), previous);
    }
}

#[test]
fn timeline_free_legacy_configuration_keeps_its_exact_serialization_and_resume_hash() {
    let original = r#"{"input":"video.mp4","output":"subtitles.srt","data_root":null,"language":"en","device":"auto","quality":"balanced","regions":[{"x":0.0,"y":0.7,"width":1.0,"height":0.3}],"exclusions":[],"start_ms":0,"end_ms":null,"threads":2,"overwrite":false,"normalize_persian":false,"min_confidence":0.7,"gpu_required":false,"accelerator_required":false}"#;
    let config: ExtractConfig = serde_json::from_str(original).unwrap();
    assert!(config.timeline.is_empty());
    assert_eq!(serde_json::to_string(&config).unwrap(), original);
    let mut saved = legacy(config.clone());
    let original_hash = saved.config_hash.clone();
    SourceIdentity::bind(config, std::path::Path::new("video.mp4"))
        .unwrap()
        .admit(&mut saved, "known source identity", "known model identity")
        .unwrap();
    assert_eq!(saved.config_hash, original_hash);
}

#[test]
fn timeline_boundaries_enablement_and_inversion_are_bound_to_checkpoint_identity() {
    let config = ExtractConfig {
        input: "video.mp4".into(),
        output: "subtitles.srt".into(),
        timeline: vec![nvsf_core::TimelineSegment {
            start_ms: 10,
            end_ms: 100,
            enabled: true,
            invert: false,
        }],
        ..Default::default()
    };
    for changed in ["start", "end", "enabled", "invert", "removed"] {
        let mut requested = config.clone();
        match changed {
            "start" => requested.timeline[0].start_ms = 20,
            "end" => requested.timeline[0].end_ms = 200,
            "enabled" => requested.timeline[0].enabled = false,
            "invert" => requested.timeline[0].invert = true,
            _ => requested.timeline.clear(),
        }
        let mut saved = legacy(config.clone());
        let original = serde_json::to_vec(&saved).unwrap();
        let bound = SourceIdentity::bind(requested, std::path::Path::new("video.mp4")).unwrap();
        assert!(
            bound
                .admit(&mut saved, "known source identity", "known model identity")
                .is_err(),
            "{changed}"
        );
        assert_eq!(serde_json::to_vec(&saved).unwrap(), original, "{changed}");
    }
}
