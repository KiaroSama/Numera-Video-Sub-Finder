use nvsf_core::maintenance::{CustomPalette, Preferences, contrast_ratio, is_valid_hex_color};
use nvsf_core::qc::{
    CueQc, analyze_cues, cue_cps, find_replace_cues, fix_overlaps_and_merge_duplicates, shift_cues,
};
use nvsf_core::time_mask::TimeMask;
use nvsf_core::{Cue, ExtractConfig, Rect, TimelineSegment, TimelineSlice};

fn make_cue(id: u64, track: u32, start_ms: u64, end_ms: u64, text: &str, conf: Option<f32>) -> Cue {
    Cue {
        id,
        track,
        start_ms,
        end_ms,
        text: text.into(),
        raw_text: text.into(),
        confidence: conf,
        reviewed: false,
        edited: false,
        crop: None,
    }
}

#[test]
fn custom_palette_validation_and_contrast_ratio() {
    let default_pal = CustomPalette::default();
    assert_eq!(default_pal.bg, "#101216");
    assert_eq!(default_pal.surface, "#181c23");
    assert_eq!(default_pal.text, "#eef1f6");
    assert_eq!(default_pal.accent, "#2d7ff9");
    default_pal
        .validate()
        .expect("default custom palette valid");

    assert!(is_valid_hex_color("#000000"));
    assert!(is_valid_hex_color("#aBcDeF"));
    assert!(!is_valid_hex_color("101216"));
    assert!(!is_valid_hex_color("#12345"));
    assert!(!is_valid_hex_color("#1234567"));
    assert!(!is_valid_hex_color("#12345g"));

    // Exercise both luminance branches (<=0.03928 and >0.03928) and both orderings.
    let dark_to_light = contrast_ratio("#000000", "#ffffff").expect("valid ratio");
    assert!((dark_to_light - 21.0).abs() < 0.01);
    let light_to_near_black = contrast_ratio("#ffffff", "#050505").expect("valid ratio");
    assert!(light_to_near_black > 19.0);
    assert!(contrast_ratio("bad", "#ffffff").is_none());
    assert!(contrast_ratio("#ffffff", "bad").is_none());

    for bad_field in ["bg", "surface", "text", "accent"] {
        let mut pal = default_pal.clone();
        match bad_field {
            "bg" => pal.bg = "bad".into(),
            "surface" => pal.surface = "bad".into(),
            "text" => pal.text = "bad".into(),
            _ => pal.accent = "bad".into(),
        }
        assert!(pal.validate().is_err(), "{bad_field} must fail validation");
    }

    let mut prefs = Preferences {
        palette: "custom".into(),
        custom_palette: None,
        ..Preferences::default()
    };
    assert!(prefs.validate().is_err());

    prefs.palette = "graphite".into();
    prefs.accent = "custom".into();
    assert!(prefs.validate().is_err());

    prefs.palette = "custom".into();
    prefs.custom_palette = Some(default_pal.clone());
    prefs.validate().expect("custom palette + accent valid");

    let mut bad_pal = default_pal;
    bad_pal.accent = "#zzz".into();
    prefs.custom_palette = Some(bad_pal);
    assert!(prefs.validate().is_err());
}

#[test]
fn qc_badges_helpers_shift_and_find_replace() {
    let clean = CueQc {
        id: 1,
        duration_ms: 1500,
        cps: 10.0,
        too_short: false,
        too_long: false,
        high_cps: false,
        overlap: false,
        duplicate_prev: false,
        low_confidence: false,
    };
    assert!(!clean.has_issue());
    assert!(clean.summary_badges().is_empty());

    let flagged = CueQc {
        id: 2,
        duration_ms: 200,
        cps: 30.0,
        too_short: true,
        too_long: true,
        high_cps: true,
        overlap: true,
        duplicate_prev: true,
        low_confidence: true,
    };
    assert!(flagged.has_issue());
    assert_eq!(
        flagged.summary_badges(),
        vec![
            "Overlap",
            "Duplicate",
            "Short",
            "Long",
            "High CPS",
            "Low conf"
        ]
    );

    let zero_dur = make_cue(1, 0, 1000, 1000, "Zero", Some(0.9));
    assert_eq!(cue_cps(&zero_dur), 0.0);

    let analyzed = analyze_cues(
        &[
            make_cue(1, 0, 0, 8000, "Very long line", Some(0.5)),
            make_cue(2, 0, 7500, 8500, "Very long line", Some(0.95)),
        ],
        0.7,
    );
    assert!(analyzed[0].too_long);
    assert!(analyzed[0].low_confidence);
    assert!(analyzed[1].overlap);
    assert!(analyzed[1].duplicate_prev);

    let (fixed, changes) = fix_overlaps_and_merge_duplicates(
        &[
            make_cue(1, 0, 0, 1000, "Hello", Some(0.7)),
            make_cue(2, 0, 1050, 2000, "hello", Some(0.95)),
            make_cue(3, 0, 1900, 2600, "Next line", Some(0.8)),
            make_cue(4, 1, 500, 1500, "Other track", Some(0.9)),
        ],
        40,
        200,
    );
    assert_eq!(changes, 2);
    assert_eq!(fixed.len(), 3);
    let merged = fixed.iter().find(|c| c.id == 1).expect("merged cue");
    assert_eq!(merged.confidence, Some(0.95));
    assert_eq!(merged.end_ms, 1860);
    assert!(merged.edited);

    let (shifted_pos, changed_pos) = shift_cues(
        &[make_cue(1, 0, 1500, 2400, "Clamp me", Some(0.9))],
        500,
        Some(2500),
    );
    assert_eq!(changed_pos, 1);
    assert_eq!(shifted_pos[0].end_ms, 2500);

    let (shifted_neg, changed_neg) = shift_cues(
        &[make_cue(1, 0, 500, 1500, "Floor", Some(0.9))],
        -5000,
        None,
    );
    assert_eq!(changed_neg, 1);
    assert_eq!(shifted_neg[0].start_ms, 0);

    let (_, changed_zero) = shift_cues(&[make_cue(1, 0, 500, 1500, "Stay", Some(0.9))], 0, None);
    assert_eq!(changed_zero, 0);

    let sample = vec![make_cue(1, 0, 0, 1000, "FOO bar foo", Some(0.9))];
    let (_, empty_count) = find_replace_cues(&sample, "", "x", false);
    assert_eq!(empty_count, 0);

    let (cs_out, cs_count) = find_replace_cues(&sample, "foo", "baz", true);
    assert_eq!(cs_count, 1);
    assert_eq!(cs_out[0].text, "FOO bar baz");

    let (ci_out, ci_count) = find_replace_cues(&sample, "foo", "baz", false);
    assert_eq!(ci_count, 2);
    assert_eq!(ci_out[0].text, "baz bar baz");

    let (blank_out, blank_count) = find_replace_cues(
        &[make_cue(1, 0, 0, 1000, "only", Some(0.9))],
        "only",
        "   ",
        false,
    );
    assert_eq!(blank_count, 0);
    assert_eq!(blank_out[0].text, "only");
}

#[test]
fn time_mask_edges_and_apply_edit() {
    let mut mask = TimeMask::default();
    assert_eq!(mask, TimeMask::new());
    assert_eq!(mask.digits(), "");

    let truncated = TimeMask::parse_paste("123456789012");
    assert_eq!(truncated.digits(), "456789012");

    assert!(!mask.push_digit('a'));
    assert!(mask.push_digit('0'));
    assert_eq!(mask.digits(), "");

    assert!(mask.push_digit('1'));
    for _ in 0..8 {
        assert!(mask.push_digit('0'));
    }
    assert!(mask.push_digit('2'));
    assert_eq!(mask.digits(), "2");

    mask.clear();
    assert_eq!(mask.digits(), "");

    assert_eq!(TimeMask::parse_paste("1:2:3:4").digits(), "1234");
    assert_eq!(
        TimeMask::parse_paste("01:02:03").formatted(),
        "01:02:03.000"
    );

    mask.apply_edit("00:05:10.250");
    assert_eq!(mask.formatted(), "00:05:10.250");
    mask.apply_edit("00:05:10.250");
    assert_eq!(mask.formatted(), "00:05:10.250");
    mask.apply_edit("00:05:10.2505");
    assert_eq!(mask.formatted(), "00:51:02.505");
    mask.apply_edit("   ");
    assert_eq!(mask.formatted(), "00:00:00.000");
}

#[test]
fn timeline_invalid_segment_and_timed_region_slices() {
    assert!("0:100:bogus".parse::<TimelineSegment>().is_err());
    let skip: TimelineSegment = "0:100:skip".parse().expect("valid skip segment");
    assert!(!skip.enabled && !skip.invert);

    let mut cfg = ExtractConfig {
        start_ms: 0,
        end_ms: Some(10_000),
        regions: vec![Rect::new(0.0, 0.7, 1.0, 0.3).expect("valid region")],
        ..ExtractConfig::default()
    };
    let untimed = cfg.timed_region_slices(0, 10_000);
    assert_eq!(
        untimed,
        vec![TimelineSlice {
            start_ms: 0,
            end_ms: 10_000,
            segment: None,
            enabled: true,
            invert: false,
        }]
    );
    assert!(cfg.timed_region_slices(5000, 5000).is_empty());

    cfg.regions = vec![
        Rect::new_timed(0.0, 0.7, 1.0, 0.3, Some(1000), Some(6000)).expect("valid timed region"),
    ];
    cfg.exclusions = vec![
        Rect::new_timed(0.0, 0.0, 0.2, 0.2, Some(3000), Some(8000)).expect("valid timed exclusion"),
        Rect::new_timed(0.1, 0.1, 0.1, 0.1, Some(500), Some(11_000))
            .expect("valid spanning exclusion"),
    ];
    let sliced: Vec<(u64, u64)> = cfg
        .timed_region_slices(2000, 9000)
        .into_iter()
        .map(|s| (s.start_ms, s.end_ms))
        .collect();
    assert_eq!(
        sliced,
        vec![(2000, 3000), (3000, 6000), (6000, 8000), (8000, 9000)]
    );
}
