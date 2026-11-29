use nvsf_core::{ExtractConfig, TimelineSegment};

fn segment(start_ms: u64, end_ms: u64, enabled: bool, invert: bool) -> TimelineSegment {
    TimelineSegment {
        start_ms,
        end_ms,
        enabled,
        invert,
    }
}

fn config() -> ExtractConfig {
    ExtractConfig {
        input: "video.mp4".into(),
        output: "video.srt".into(),
        ..Default::default()
    }
}

#[test]
fn legacy_settings_keep_the_same_serialized_identity_and_full_range() {
    let original = config();
    let json = serde_json::to_value(&original).unwrap();
    assert!(json.get("timeline").is_none());
    let restored: ExtractConfig = serde_json::from_value(json).unwrap();
    assert!(restored.timeline.is_empty());
    let slices = restored.timeline_slices(10, 90);
    assert_eq!(slices.len(), 1);
    assert_eq!(
        (
            slices[0].start_ms,
            slices[0].end_ms,
            slices[0].enabled,
            slices[0].invert
        ),
        (10, 90, true, false)
    );
}

#[test]
fn one_long_frame_is_partitioned_at_every_half_open_policy_boundary() {
    let mut cfg = config();
    cfg.timeline = vec![
        segment(20, 40, true, false),
        segment(40, 60, true, true),
        segment(70, 80, false, true),
    ];
    cfg.validate().unwrap();
    let slices = cfg.timeline_slices(10, 90);
    let actual: Vec<_> = slices
        .iter()
        .map(|s| (s.start_ms, s.end_ms, s.enabled, s.invert))
        .collect();
    assert_eq!(
        actual,
        vec![
            (10, 20, false, false),
            (20, 40, true, false),
            (40, 60, true, true),
            (60, 70, false, false),
            (70, 80, false, true),
            (80, 90, false, false)
        ]
    );
    assert_eq!(cfg.timeline_segment_at(39), Some(0));
    assert_eq!(cfg.timeline_segment_at(40), Some(1));
    assert_eq!(cfg.timeline_segment_at(60), None);
    assert!(cfg.timeline_slices(20, 20).is_empty());
}

#[test]
fn interval_policy_clips_to_global_range_without_retiming_source() {
    let mut cfg = config();
    cfg.start_ms = 25;
    cfg.end_ms = Some(55);
    cfg.timeline = vec![segment(20, 40, true, false), segment(40, 60, true, true)];
    let slices = cfg.timeline_slices(0, 100);
    assert_eq!(slices.len(), 2);
    assert_eq!((slices[0].start_ms, slices[0].end_ms), (25, 40));
    assert_eq!((slices[1].start_ms, slices[1].end_ms), (40, 55));
    assert!(cfg.timeline_slices(55, 100).is_empty());
}

#[test]
fn timeline_rejects_overlap_reversed_intervals_and_unbounded_lists() {
    let mut cfg = config();
    for invalid in [
        vec![segment(5, 5, true, false)],
        vec![segment(9, 5, true, false)],
        vec![segment(5, 10, true, false), segment(9, 15, true, false)],
        vec![segment(20, 30, true, false), segment(0, 10, true, false)],
        (0..257)
            .map(|i| segment(i * 2, i * 2 + 1, true, false))
            .collect(),
    ] {
        cfg.timeline = invalid;
        assert!(cfg.validate().is_err());
    }
    cfg.timeline = vec![segment(0, 10, true, false), segment(10, 20, false, false)];
    cfg.validate().unwrap();
}

#[test]
fn timeline_round_trip_preserves_skipped_and_inverted_intervals() {
    let mut cfg = config();
    cfg.timeline = vec![
        segment(0, 40, false, false),
        segment(40, u64::MAX, true, true),
    ];
    cfg.validate().unwrap();
    let restored: ExtractConfig =
        serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
    assert_eq!(restored, cfg);
    let slices = restored.timeline_slices(u64::MAX - 1, u64::MAX);
    assert_eq!(slices.len(), 1);
    assert_eq!(slices[0].end_ms, u64::MAX);
    assert!(slices[0].invert);
}

#[test]
fn command_line_segments_have_an_unambiguous_validated_mode() {
    assert_eq!(
        "10:20:ocr".parse::<TimelineSegment>().unwrap(),
        segment(10, 20, true, false)
    );
    assert_eq!(
        "10:20:invert".parse::<TimelineSegment>().unwrap(),
        segment(10, 20, true, true)
    );
    assert_eq!(
        "10:20:skip".parse::<TimelineSegment>().unwrap(),
        segment(10, 20, false, false)
    );
    for invalid in [
        "10:20",
        "20:10:ocr",
        "10:20:reverse",
        "x:20:ocr",
        "0:0:ocr",
        "10:20:ocr:extra",
    ] {
        assert!(invalid.parse::<TimelineSegment>().is_err(), "{invalid}");
    }
}
