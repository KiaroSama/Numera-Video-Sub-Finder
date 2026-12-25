use nvsf_core::{ExtractConfig, TimelineSegment};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DragKind {
    Move,
    TrimStart,
    TrimEnd,
}

/// Publishes a validated edit and keeps every timeline segment inside the global range.
pub(crate) fn apply(config: &mut ExtractConfig, timeline: Vec<TimelineSegment>) {
    if let Some(start) = timeline.iter().map(|segment| segment.start_ms).min() {
        config.start_ms = config.start_ms.min(start);
    }
    if let Some(end) = timeline.iter().map(|segment| segment.end_ms).max() {
        config.end_ms = config.end_ms.map(|current| current.max(end));
    }
    config.timeline = timeline;
}

#[cfg(test)]
pub(crate) fn pointer_time(client_x: f64, left: f64, width: f64, duration: u64) -> Option<u64> {
    if ![client_x, left, width]
        .iter()
        .all(|value| value.is_finite())
        || width <= 0.0
        || duration == 0
    {
        return None;
    }
    let fraction = ((client_x - left) / width).clamp(0.0, 1.0);
    if fraction == 1.0 {
        return Some(duration);
    }
    Some(((fraction * duration as f64).round() as u64).min(duration))
}

/// Chooses a 1/2/5 decimal step with about five to ten divisions in an ordinary view.
#[cfg(test)]
pub(crate) fn ruler_step(visible_ms: u64) -> u64 {
    let target = (visible_ms / 10 + u64::from(!visible_ms.is_multiple_of(10))).max(1);
    let mut magnitude = 1u64;
    while magnitude <= target / 10 {
        magnitude *= 10;
    }
    for factor in [1, 2, 5, 10] {
        let step = magnitude.saturating_mul(factor);
        if step >= target {
            return step;
        }
    }
    u64::MAX
}

pub(crate) fn drag(
    config: &ExtractConfig,
    index: usize,
    kind: DragKind,
    delta_ms: i64,
    duration: u64,
    snap: Option<(u64, u64)>,
) -> Result<(Vec<TimelineSegment>, usize), String> {
    config
        .validate_timeline()
        .map_err(|error| error.to_string())?;
    let mut segment = config
        .timeline
        .get(index)
        .cloned()
        .ok_or("Select an existing segment.")?;
    if duration == 0 || segment.end_ms > duration {
        return Err("The segment must fit inside the loaded video.".into());
    }
    let lower = index
        .checked_sub(1)
        .map_or(0, |previous| config.timeline[previous].end_ms);
    let upper = config
        .timeline
        .get(index + 1)
        .map_or(duration, |next| next.start_ms.min(duration));
    let shifted = |at: u64, minimum: u64, maximum: u64| {
        (i128::from(at) + i128::from(delta_ms)).clamp(i128::from(minimum), i128::from(maximum))
            as u64
    };
    let snap_edge = |at: u64, minimum: u64, maximum: u64| match snap {
        Some((target, tolerance))
            if (minimum..=maximum).contains(&target) && at.abs_diff(target) <= tolerance =>
        {
            target
        }
        _ => at,
    };
    match kind {
        DragKind::Move => {
            let length = segment.end_ms - segment.start_ms;
            let maximum = upper
                .checked_sub(length)
                .filter(|maximum| *maximum >= lower)
                .ok_or("The segment does not fit between its neighbors.")?;
            let mut start = shifted(segment.start_ms, lower, maximum);
            if let Some((target, tolerance)) = snap {
                let mut closest = None;
                for (edge, candidate) in [
                    (start, Some(target)),
                    (start + length, target.checked_sub(length)),
                ] {
                    let distance = edge.abs_diff(target);
                    if let Some(candidate) = candidate
                        && (lower..=maximum).contains(&candidate)
                        && distance <= tolerance
                        && closest.is_none_or(|(best, _)| distance < best)
                    {
                        closest = Some((distance, candidate));
                    }
                }
                if let Some((_, snapped)) = closest {
                    start = snapped;
                }
            }
            segment.start_ms = start;
            segment.end_ms = start + length;
        }
        DragKind::TrimStart => {
            let maximum = segment.end_ms - 1;
            segment.start_ms = snap_edge(shifted(segment.start_ms, lower, maximum), lower, maximum);
        }
        DragKind::TrimEnd => {
            let minimum = segment.start_ms + 1;
            segment.end_ms = snap_edge(shifted(segment.end_ms, minimum, upper), minimum, upper);
        }
    }
    replace(config, Some(index), segment, duration)
}

/// Validate on a detached copy so a rejected edit cannot damage the saved draft.
pub(crate) fn replace(
    config: &ExtractConfig,
    index: Option<usize>,
    segment: TimelineSegment,
    duration: u64,
) -> Result<(Vec<TimelineSegment>, usize), String> {
    if duration == 0 || segment.end_ms > duration {
        return Err("The segment must fit inside the loaded video.".into());
    }
    let mut candidate = config.clone();
    if let Some(index) = index {
        *candidate
            .timeline
            .get_mut(index)
            .ok_or("Select an existing segment.")? = segment.clone();
    } else {
        candidate.timeline.push(segment.clone());
    }
    candidate.timeline.sort_by_key(|segment| segment.start_ms);
    candidate.validate_timeline().map_err(|e| e.to_string())?;
    let selected = candidate
        .timeline
        .iter()
        .position(|item| item == &segment)
        .ok_or("The edited segment was not retained.")?;
    Ok((candidate.timeline, selected))
}

pub(crate) fn split(
    config: &ExtractConfig,
    index: usize,
    at_ms: u64,
) -> Result<Vec<TimelineSegment>, String> {
    let mut candidate = config.clone();
    let segment = candidate
        .timeline
        .get_mut(index)
        .ok_or("Select a segment to split.")?;
    if at_ms <= segment.start_ms || at_ms >= segment.end_ms {
        return Err("Place the playhead strictly inside the selected segment.".into());
    }
    let mut after = segment.clone();
    after.start_ms = at_ms;
    segment.end_ms = at_ms;
    candidate.timeline.insert(index + 1, after);
    candidate.validate_timeline().map_err(|e| e.to_string())?;
    Ok(candidate.timeline)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(start_ms: u64, end_ms: u64) -> TimelineSegment {
        TimelineSegment {
            start_ms,
            end_ms,
            enabled: true,
            invert: false,
        }
    }

    #[test]
    fn inserting_and_resizing_keep_chronological_selection_and_reject_overlap_atomically() {
        let cfg = ExtractConfig {
            timeline: vec![segment(50, 80)],
            ..Default::default()
        };
        let (timeline, selected) = replace(&cfg, None, segment(10, 40), 100).unwrap();
        assert_eq!(selected, 0);
        assert_eq!(timeline, vec![segment(10, 40), segment(50, 80)]);
        let cfg = ExtractConfig { timeline, ..cfg };
        for bad in [segment(20, 60), segment(50, 101), segment(60, 60)] {
            assert!(replace(&cfg, Some(1), bad, 100).is_err());
            assert_eq!(cfg.timeline, vec![segment(10, 40), segment(50, 80)]);
        }
        assert!(replace(&cfg, Some(10), segment(0, 5), 100).is_err());
    }

    #[test]
    fn split_preserves_inversion_and_ocr_flags_without_zero_length_or_overflow() {
        let mut selected = segment(10, 100);
        selected.invert = true;
        selected.enabled = false;
        let cfg = ExtractConfig {
            timeline: vec![selected],
            ..Default::default()
        };
        let split = split(&cfg, 0, 40).unwrap();
        assert_eq!(split.len(), 2);
        assert_eq!(
            (
                split[0].start_ms,
                split[0].end_ms,
                split[1].start_ms,
                split[1].end_ms
            ),
            (10, 40, 40, 100)
        );
        assert!(split.iter().all(|s| s.invert && !s.enabled));
        for at in [0, 10, 100, u64::MAX] {
            assert!(super::split(&cfg, 0, at).is_err());
        }
        let full = ExtractConfig {
            timeline: (0..256).map(|i| segment(i * 4, i * 4 + 4)).collect(),
            ..Default::default()
        };
        assert!(super::split(&full, 0, 2).is_err());
        assert!(replace(&full, None, segment(1100, 1200), 1200).is_err());
    }

    fn neighbors() -> ExtractConfig {
        let mut selected = segment(30, 50);
        selected.enabled = false;
        selected.invert = true;
        ExtractConfig {
            timeline: vec![segment(10, 20), selected, segment(60, 80)],
            ..Default::default()
        }
    }

    #[test]
    fn moves_preserve_length_flags_and_the_input_while_clamping_neighbor_collisions() {
        let config = neighbors();
        let unchanged = config.clone();
        for (delta, expected) in [(i64::MIN, (20, 40)), (5, (35, 55)), (i64::MAX, (40, 60))] {
            let (timeline, selected) = drag(&config, 1, DragKind::Move, delta, 100, None).unwrap();
            assert_eq!(selected, 1);
            assert_eq!((timeline[1].start_ms, timeline[1].end_ms), expected);
            assert_eq!(timeline[1].end_ms - timeline[1].start_ms, 20);
            assert!(timeline[1].invert && !timeline[1].enabled);
            assert_eq!(timeline[0], config.timeline[0]);
            assert_eq!(timeline[2], config.timeline[2]);
            assert_eq!(config, unchanged);
        }
        assert!(drag(&config, usize::MAX, DragKind::Move, 1, 100, None).is_err());
        assert!(drag(&config, 1, DragKind::Move, 1, 0, None).is_err());
        assert!(drag(&config, 1, DragKind::Move, 1, 40, None).is_err());
        assert_eq!(config, unchanged);
    }

    #[test]
    fn trims_keep_one_millisecond_and_never_cross_the_neighbor_or_other_edge() {
        let config = neighbors();
        for (kind, delta, expected) in [
            (DragKind::TrimStart, i64::MIN, (20, 50)),
            (DragKind::TrimStart, i64::MAX, (49, 50)),
            (DragKind::TrimEnd, i64::MIN, (30, 31)),
            (DragKind::TrimEnd, i64::MAX, (30, 60)),
        ] {
            let (timeline, selected) = drag(&config, 1, kind, delta, 100, None).unwrap();
            assert_eq!(selected, 1);
            assert_eq!((timeline[1].start_ms, timeline[1].end_ms), expected);
            assert!(timeline[1].invert && !timeline[1].enabled);
        }
    }

    #[test]
    fn snapping_checks_both_move_edges_and_refuses_targets_outside_neighbor_bounds() {
        let config = neighbors();
        for (kind, delta, snap, expected) in [
            (DragKind::Move, 4, (35, 2), (35, 55)),
            (DragKind::Move, 4, (55, 2), (35, 55)),
            (DragKind::Move, 4, (55, 0), (34, 54)),
            (DragKind::Move, 4, (54, 0), (34, 54)),
            (DragKind::Move, i64::MIN, (19, 2), (20, 40)),
            (DragKind::Move, i64::MAX, (61, 2), (40, 60)),
            (DragKind::TrimStart, -9, (20, 2), (20, 50)),
            (DragKind::TrimStart, -9, (19, 2), (21, 50)),
            (DragKind::TrimStart, 19, (50, 2), (49, 50)),
            (DragKind::TrimEnd, 9, (60, 2), (30, 60)),
            (DragKind::TrimEnd, 9, (61, 2), (30, 59)),
            (DragKind::TrimEnd, -19, (30, 2), (30, 31)),
        ] {
            let (timeline, _) = drag(&config, 1, kind, delta, 100, Some(snap)).unwrap();
            assert_eq!(
                (timeline[1].start_ms, timeline[1].end_ms),
                expected,
                "{kind:?}, delta={delta}, snap={snap:?}"
            );
        }
    }

    #[test]
    fn long_video_moves_and_extreme_negative_deltas_do_not_overflow() {
        let config = ExtractConfig {
            timeline: vec![segment(u64::MAX - 500, u64::MAX - 100)],
            ..Default::default()
        };
        let (timeline, _) = drag(&config, 0, DragKind::Move, i64::MAX, u64::MAX, None).unwrap();
        assert_eq!(
            (timeline[0].start_ms, timeline[0].end_ms),
            (u64::MAX - 400, u64::MAX)
        );
        let (trimmed, _) = drag(
            &config,
            0,
            DragKind::TrimEnd,
            i64::MAX,
            u64::MAX,
            Some((u64::MAX, 0)),
        )
        .unwrap();
        assert_eq!(trimmed[0].end_ms, u64::MAX);
        let small = ExtractConfig {
            timeline: vec![segment(100, 200)],
            ..Default::default()
        };
        let (timeline, _) = drag(&small, 0, DragKind::Move, i64::MIN, 1000, None).unwrap();
        assert_eq!((timeline[0].start_ms, timeline[0].end_ms), (0, 100));
    }

    #[test]
    fn publishing_disjoint_ranges_expands_global_bounds_so_both_are_processed() {
        let mut config = ExtractConfig {
            start_ms: 3000,
            end_ms: Some(4000),
            timeline: vec![segment(1000, 2000)],
            ..Default::default()
        };
        let (timeline, selected) = replace(&config, None, segment(3000, 4000), 5000).unwrap();
        assert_eq!(selected, 1);
        apply(&mut config, timeline);
        assert_eq!((config.start_ms, config.end_ms), (1000, Some(4000)));
        assert_eq!(
            config
                .timeline_slices(0, 5000)
                .into_iter()
                .filter(|slice| slice.enabled)
                .map(|slice| (slice.start_ms, slice.end_ms))
                .collect::<Vec<_>>(),
            [(1000, 2000), (3000, 4000)]
        );
        config.start_ms = 500;
        config.end_ms = Some(750);
        let (timeline, _) = replace(&config, None, segment(500, 750), 5000).unwrap();
        apply(&mut config, timeline);
        assert_eq!((config.start_ms, config.end_ms), (500, Some(4000)));
        apply(&mut config, Vec::new());
        assert_eq!((config.start_ms, config.end_ms), (500, Some(4000)));
        config.end_ms = None;
        apply(&mut config, vec![segment(100, 200)]);
        assert_eq!((config.start_ms, config.end_ms), (100, None));
    }

    #[test]
    fn pointer_coordinates_clamp_exact_endpoints_and_reject_nonfinite_or_empty_geometry() {
        for (x, expected) in [
            (-100.0, 0),
            (100.0, 0),
            (250.0, 500),
            (400.0, 1000),
            (999.0, 1000),
        ] {
            assert_eq!(pointer_time(x, 100.0, 300.0, 1000), Some(expected));
        }
        assert_eq!(pointer_time(400.0, 100.0, 300.0, u64::MAX), Some(u64::MAX));
        assert_eq!(
            pointer_time(250.0, 100.0, 300.0, 360_000_000_000),
            Some(180_000_000_000)
        );
        for (x, left, width, duration) in [
            (f64::NAN, 0.0, 100.0, 100),
            (0.0, f64::INFINITY, 100.0, 100),
            (0.0, 0.0, f64::INFINITY, 100),
            (0.0, 0.0, 0.0, 100),
            (0.0, 0.0, -100.0, 100),
            (0.0, 0.0, 100.0, 0),
        ] {
            assert_eq!(pointer_time(x, left, width, duration), None);
        }
    }

    #[test]
    fn ruler_uses_bounded_nice_steps_for_tiny_and_very_long_views() {
        for (visible, expected) in [
            (0, 1),
            (1, 1),
            (10, 1),
            (11, 2),
            (20, 2),
            (21, 5),
            (50, 5),
            (51, 10),
            (100, 10),
            (101, 20),
            (1000, 100),
            (u64::MAX, 2_000_000_000_000_000_000),
        ] {
            let step = ruler_step(visible);
            assert_eq!(step, expected, "visible={visible}");
            assert!(step > 0);
            assert!(visible / step <= 10);
        }
    }
}
