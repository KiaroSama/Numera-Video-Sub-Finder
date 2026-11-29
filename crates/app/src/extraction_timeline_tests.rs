use super::*;
use nvsf_core::{Rect, TimelineSegment};

fn config(timeline: Vec<TimelineSegment>) -> ExtractConfig {
    ExtractConfig {
        input: "video.mp4".into(),
        output: "subtitles.srt".into(),
        timeline,
        ..Default::default()
    }
}

fn segment(start_ms: u64, end_ms: u64, enabled: bool, invert: bool) -> TimelineSegment {
    TimelineSegment {
        start_ms,
        end_ms,
        enabled,
        invert,
    }
}

fn recognition() -> Option<Recognition> {
    Some(Recognition {
        text: "same visible subtitle".into(),
        confidence: Some(0.9),
        crop: Some("original-source-crop.png".into()),
    })
}

#[test]
fn legacy_empty_timeline_keeps_one_appearance_and_cached_observations_across_frames() {
    let config = config(vec![]);
    let mut timeline = Timeline::restore(&config, &[], 0).unwrap();
    let mut fresh = Vec::new();
    for (start, end) in [(0, 33), (33, 200), (200, 250)] {
        assert!(
            timeline
                .observe_frame(&config, start, end, |_, slice, cache| {
                    assert!(slice.enabled && !slice.invert);
                    fresh.push(cache.signature.is_empty());
                    cache.signature = vec![17];
                    Ok(recognition())
                })
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(fresh, [true, false, false]);
    let cues = timeline.finish();
    assert_eq!(cues.len(), 1);
    assert_eq!((cues[0].start_ms, cues[0].end_ms), (0, 250));
}

#[test]
fn vfr_frame_slices_skip_gaps_and_split_even_identical_adjacent_policies() {
    let config = config(vec![
        segment(0, 75, true, false),
        segment(75, 125, true, false),
        segment(125, 150, false, false),
        segment(175, 240, true, true),
    ]);
    config.validate().unwrap();
    let mut timeline = Timeline::restore(&config, &[], 0).unwrap();
    let mut cues = Vec::new();
    let mut observed = Vec::new();
    for (start, end) in [(0, 33), (33, 200), (200, 250)] {
        cues.extend(
            timeline
                .observe_frame(&config, start, end, |_, slice, cache| {
                    observed.push((
                        slice.start_ms,
                        slice.end_ms,
                        slice.invert,
                        cache.signature.is_empty(),
                    ));
                    if cache.signature.is_empty() {
                        assert!(cache.candidate.is_none());
                        assert_eq!(cache.last_ocr_ms, 0);
                    }
                    cache.signature = vec![23];
                    cache.candidate = recognition();
                    cache.last_ocr_ms = slice.start_ms;
                    Ok(cache.candidate.clone())
                })
                .unwrap(),
        );
    }
    cues.extend(timeline.finish());
    assert_eq!(
        observed,
        [
            (0, 33, false, true),
            (33, 75, false, false),
            (75, 125, false, true),
            (175, 200, true, true),
            (200, 240, true, false),
        ]
    );
    assert_eq!(
        cues.iter()
            .map(|cue| (cue.start_ms, cue.end_ms))
            .collect::<Vec<_>>(),
        [(0, 75), (75, 125), (175, 240)]
    );
    assert!(timeline.active().is_empty());
    assert!(
        cues.iter()
            .all(|cue| cue.raw_text == "same visible subtitle")
    );
}

#[test]
fn disabled_timeline_never_invokes_recognition_and_global_bounds_clip_appearances() {
    let disabled = config(vec![segment(10, 90, false, true)]);
    let mut timeline = Timeline::restore(&disabled, &[], 0).unwrap();
    assert!(
        timeline
            .observe_frame(&disabled, 0, 100, |_, _, _| {
                panic!("Disabled segments and gaps must not invoke OCR")
            })
            .unwrap()
            .is_empty()
    );
    assert!(timeline.active().is_empty());

    let mut bounded = config(vec![segment(0, 200, true, false)]);
    bounded.start_ms = 25;
    bounded.end_ms = Some(175);
    let mut timeline = Timeline::restore(&bounded, &[], 25).unwrap();
    timeline
        .observe_frame(&bounded, 0, 200, |_, _, _| Ok(recognition()))
        .unwrap();
    let cue = timeline.finish().pop().unwrap();
    assert_eq!((cue.start_ms, cue.end_ms), (25, 175));
}

#[test]
fn a_leading_gap_inside_the_covering_frame_stays_unobserved_until_its_exact_boundary() {
    let mut config = config(vec![segment(75, 125, true, false)]);
    config.start_ms = 25;
    config.end_ms = Some(150);
    let mut timeline = Timeline::restore(&config, &[], 25).unwrap();
    let mut observed = Vec::new();
    let mut cues = Vec::new();
    for (start, end) in [(0, 100), (100, 150)] {
        cues.extend(
            timeline
                .observe_frame(&config, start, end, |_, slice, _| {
                    observed.push((slice.start_ms, slice.end_ms));
                    Ok(recognition())
                })
                .unwrap(),
        );
    }
    cues.extend(timeline.finish());
    assert_eq!(observed, [(75, 100), (100, 125)]);
    assert_eq!(cues.len(), 1);
    assert_eq!((cues[0].start_ms, cues[0].end_ms), (75, 125));
}

#[test]
fn resume_preserves_active_text_inside_a_segment_and_finishes_it_at_an_exact_boundary() {
    let config = config(vec![
        segment(0, 100, true, false),
        segment(100, 200, true, false),
    ]);
    for (processed, expected_finished, expected_start) in [(75, 0, 25), (100, 1, 100)] {
        let active = Cue::new(7, 0, 25, processed, "same visible subtitle".into()).unwrap();
        let mut timeline = Timeline::restore(&config, &[active.clone()], processed).unwrap();
        let finished = timeline
            .observe_frame(&config, processed, processed + 25, |_, _, cache| {
                assert!(
                    cache.signature.is_empty(),
                    "Resume must refresh recognition"
                );
                Ok(recognition())
            })
            .unwrap();
        assert_eq!(finished.len(), expected_finished);
        if expected_finished == 1 {
            assert_eq!(finished[0], active);
        }
        let remaining = timeline.active();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].start_ms, expected_start);
        assert_eq!(remaining[0].end_ms, processed + 25);
    }
}

#[test]
fn partial_multi_region_frame_failure_does_not_publish_finished_cues_and_saved_state_retries() {
    let mut config = config(vec![segment(0, 100, true, false)]);
    config.regions.push(Rect::default());
    let mut timeline = Timeline::restore(&config, &[], 0).unwrap();
    timeline
        .observe_frame(&config, 0, 40, |_, _, _| Ok(recognition()))
        .unwrap();
    let committed = timeline.active();
    let result = timeline.observe_frame(&config, 40, 80, |track, _, _| {
        if track == 1 {
            return Err(crate::AppError::Cancelled);
        }
        Ok(Some(Recognition {
            text: "partial observation".into(),
            confidence: Some(0.9),
            crop: None,
        }))
    });
    assert!(matches!(result, Err(crate::AppError::Cancelled)));
    assert!(committed.iter().all(|cue| cue.end_ms == 40));
    let mut resumed = Timeline::restore(&config, &committed, 40).unwrap();
    assert!(
        resumed
            .observe_frame(&config, 40, 80, |_, _, _| Ok(recognition()))
            .unwrap()
            .is_empty()
    );
    let complete = resumed.finish();
    assert_eq!(complete.len(), 2);
    assert!(complete.iter().all(|cue| {
        cue.start_ms == 0 && cue.end_ms == 80 && cue.raw_text == "same visible subtitle"
    }));
}
