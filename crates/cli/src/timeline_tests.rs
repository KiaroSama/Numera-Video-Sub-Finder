use crate::{Cli, Commands, config_out_ext};
use clap::Parser;

#[test]
fn extraction_flags_reach_the_worker_configuration_without_retiming() {
    let cli = Cli::try_parse_from([
        "nvsf",
        "extract",
        "--input",
        "video.mp4",
        "--output",
        "video.srt",
        "--segment",
        "100:200:ocr",
        "--segment",
        "300:400:invert",
        "--segment",
        "500:600:skip",
    ])
    .unwrap();
    let Commands::Extract(args) = cli.command else {
        panic!("extract parser")
    };
    let config = crate::config(args, None).unwrap();
    assert_eq!(config.timeline.len(), 3);
    assert_eq!(
        (config.timeline[1].start_ms, config.timeline[1].end_ms),
        (300, 400)
    );
    assert!(config.timeline[1].enabled && config.timeline[1].invert);
    assert!(!config.timeline[2].enabled);
    config.validate().unwrap();
}

#[test]
fn overlapping_segments_fail_preflight_before_any_media_or_model_access() {
    for command in ["extract", "benchmark", "bulk"] {
        let mut args = vec!["nvsf", command, "--input", "missing.mp4"];
        if command != "bulk" {
            args.extend(["--output", "missing.srt"]);
        }
        args.extend(["--segment", "10:40:ocr", "--segment", "30:50:invert"]);
        let cli = Cli::try_parse_from(args).unwrap();
        let error = crate::preflight::validate(&cli).unwrap_err().to_string();
        assert!(error.contains("non-overlapping"), "{command}: {error}");
    }
    let cli = Cli::try_parse_from([
        "nvsf",
        "queue",
        "add",
        "--input",
        "missing.mp4",
        "--output",
        "missing.srt",
        "--segment",
        "10:40:ocr",
        "--segment",
        "30:50:invert",
    ])
    .unwrap();
    assert!(
        crate::preflight::validate(&cli)
            .unwrap_err()
            .to_string()
            .contains("non-overlapping")
    );
}

#[test]
fn config_out_ext_recognizes_supported_extensions() {
    assert_eq!(config_out_ext("out.srt"), Some("srt"));
    assert_eq!(config_out_ext("out.VTT"), Some("vtt"));
    assert_eq!(config_out_ext("out.ass"), Some("ass"));
    assert_eq!(config_out_ext("out.txt"), Some("txt"));
    assert_eq!(config_out_ext("out.json"), Some("json"));
    assert_eq!(config_out_ext("out.bin"), None);
    assert_eq!(config_out_ext("noext"), None);
}
