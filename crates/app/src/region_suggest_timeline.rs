//! Temporal activity segmentation for smart subtitle region suggestion.
//!
//! Turns per-band chronological detections into timed `Rect` intervals
//! (`start_ms..end_ms`) so subtitle-free stretches emit no region box while
//! brief dialogue pauses under `MERGE_GAP_MS` stay merged cleanly.

use crate::region_suggest_bands::Band;
use crate::{Result, fail};
use nvsf_core::{MAX_CONCURRENT_REGIONS, MAX_REGIONS, Rect};
use std::collections::BTreeSet;

/// Dialogue pauses shorter than 6 seconds inside the same spatial zone merge
/// into one continuous timed region.
pub const MERGE_GAP_MS: u64 = 6_000;

/// Minimum confirmed silent span at intro/outro or mid-video to split a band.
const MIN_SILENT_SPLIT_MS: u64 = 2_000;

/// Extra safety padding around detected onset/offset timestamps when snapping
/// to sampled frames.
const BOUNDARY_PAD_MS: u64 = 250;

/// Compute padded normalized bounds for a single subset of rectangles.
pub(crate) fn bounds_of_rects(rects: &[Rect], vertical: bool) -> Option<Rect> {
    if rects.is_empty() {
        return None;
    }
    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    for r in rects {
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_x = max_x.max(r.x + r.width);
        max_y = max_y.max(r.y + r.height);
    }
    let (px, py) = if vertical {
        (0.015, 0.022)
    } else {
        (0.015, 0.012)
    };
    let left = (min_x - px).max(0.0);
    let top = (min_y - py).max(0.0);
    let right = (max_x + px).min(1.0);
    let bottom = (max_y + py).min(1.0);
    Rect::new(left, top, right - left, bottom - top).ok()
}

/// Convert a band's active sample indices into merged chronological intervals
/// `[start_ms, end_ms]` honoring `MERGE_GAP_MS` and keeping confirmed silent
/// sample timestamps outside every interval.
pub(crate) fn build_intervals(
    active_moments: &BTreeSet<usize>,
    sample_times_ms: &[u64],
    duration_ms: u64,
    merge_gap_ms: u64,
) -> Vec<(u64, u64)> {
    if active_moments.is_empty() || sample_times_ms.is_empty() {
        return Vec::new();
    }
    let n = sample_times_ms.len();
    let max_t = duration_ms.max(sample_times_ms[n - 1]);

    // Step 1: coalesce runs of consecutive active sample indices.
    let mut raw: Vec<(u64, u64)> = Vec::new();
    let mut run_start: Option<usize> = None;
    let mut run_end: usize = 0;

    for idx in 0..n {
        if active_moments.contains(&idx) {
            if run_start.is_none() {
                run_start = Some(idx);
            }
            run_end = idx;
        } else if let Some(s) = run_start.take() {
            raw.push(span_for_run(s, run_end, sample_times_ms, max_t));
        }
    }
    if let Some(s) = run_start {
        raw.push(span_for_run(s, run_end, sample_times_ms, max_t));
    }

    // Step 2: merge adjacent intervals whose gap is strictly less than merge_gap_ms.
    let mut merged: Vec<(u64, u64)> = Vec::with_capacity(raw.len());
    for (start, end) in raw {
        if let Some(prev) = merged.last_mut()
            && start <= prev.1.saturating_add(merge_gap_ms)
        {
            prev.1 = prev.1.max(end);
            continue;
        }
        if end > start {
            merged.push((start, end));
        }
    }
    merged
}

fn span_for_run(start_idx: usize, end_idx: usize, times: &[u64], duration_ms: u64) -> (u64, u64) {
    let start_t = times[start_idx];
    let end_t = times[end_idx];

    let left_edge = if start_idx == 0 {
        // Active from the very first sample: extend back to 0 unless a long silent intro exists.
        if start_t <= MIN_SILENT_SPLIT_MS {
            0
        } else {
            start_t.saturating_sub(BOUNDARY_PAD_MS)
        }
    } else {
        let prev_silent = times[start_idx - 1];
        let mid = prev_silent + (start_t.saturating_sub(prev_silent)) / 2;
        mid.max(prev_silent.saturating_add(1))
    };

    let right_edge = if end_idx + 1 >= times.len() {
        if duration_ms.saturating_sub(end_t) <= MIN_SILENT_SPLIT_MS {
            duration_ms
        } else {
            end_t.saturating_add(BOUNDARY_PAD_MS).min(duration_ms)
        }
    } else {
        let next_silent = times[end_idx + 1];
        let mid = end_t + (next_silent.saturating_sub(end_t)) / 2;
        mid.min(next_silent.saturating_sub(1))
            .max(end_t.saturating_add(1))
    };

    (left_edge, right_edge.max(left_edge.saturating_add(1)))
}

/// Segment selected spatial bands into timed `Rect`s.
///
/// If a band is active across virtually the entire clip (no silent stretch
/// exceeding `MIN_SILENT_SPLIT_MS`), it stays untimed (`None..None`) so
/// existing full-clip workflows stay clean. When silent gaps exist (e.g. anime
/// OP/ED/action scenes without subtitles), only active intervals receive timed
/// regions.
pub(crate) fn segment_bands(
    chosen_bands: &[(f64, &Band, Rect)],
    sample_times_ms: &[u64],
    duration_ms: u64,
    is_short_witness: bool,
) -> Result<Vec<Rect>> {
    if chosen_bands.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }
    if is_short_witness || sample_times_ms.len() < 4 {
        let mut out: Vec<Rect> = chosen_bands.iter().map(|(_, _, r)| *r).collect();
        out.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        return Ok(out);
    }

    let n = sample_times_ms.len();
    let max_t = duration_ms.max(sample_times_ms[n - 1]);
    let mut result: Vec<Rect> = Vec::new();
    let capped_bands = chosen_bands.iter().take(MAX_CONCURRENT_REGIONS);

    for &(_, band, base_rect) in capped_bands {
        let active_count = band.moments.len();
        let all_active = active_count >= n;
        let only_tiny_edges = active_count * 10 >= n * 9 && !has_silent_run(&band.moments, n, 2);

        if all_active || only_tiny_edges {
            result.push(base_rect);
            continue;
        }

        let intervals = build_intervals(&band.moments, sample_times_ms, max_t, MERGE_GAP_MS);
        if intervals.is_empty() {
            continue;
        }
        // If merging yielded a single interval covering almost the full clip, leave untimed.
        if intervals.len() == 1
            && intervals[0].0 <= MIN_SILENT_SPLIT_MS
            && max_t.saturating_sub(intervals[0].1) <= MIN_SILENT_SPLIT_MS
        {
            result.push(base_rect);
            continue;
        }

        for (start_ms, end_ms) in intervals {
            // Use the band's tight global bounds (computed via coverage histogram)
            // intersected gently with per-interval samples when wide enough.
            let timed = base_rect.with_window(Some(start_ms), Some(end_ms))?;
            result.push(timed);
        }
    }

    // Enforce global MAX_REGIONS by merging nearest adjacent timed regions on the same spatial box.
    while result.len() > MAX_REGIONS {
        let Some(pos) = find_closest_pair(&result) else {
            break;
        };
        let b = result.remove(pos + 1);
        let a = &mut result[pos];
        a.start_ms = match (a.start_ms, b.start_ms) {
            (Some(sa), Some(sb)) => Some(sa.min(sb)),
            _ => None,
        };
        a.end_ms = match (a.end_ms, b.end_ms) {
            (Some(ea), Some(eb)) => Some(ea.max(eb)),
            _ => None,
        };
    }

    if result.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }

    // Sort top-to-bottom by spatial zone, then chronologically.
    result.sort_by(|a, b| {
        a.y.total_cmp(&b.y)
            .then(a.start_ms.unwrap_or(0).cmp(&b.start_ms.unwrap_or(0)))
            .then(a.x.total_cmp(&b.x))
    });
    Ok(result)
}

fn has_silent_run(active: &BTreeSet<usize>, total: usize, min_len: usize) -> bool {
    let mut run = 0usize;
    for i in 0..total {
        if active.contains(&i) {
            run = 0;
        } else {
            run += 1;
            if run >= min_len {
                return true;
            }
        }
    }
    false
}

fn find_closest_pair(rects: &[Rect]) -> Option<usize> {
    let mut best: Option<(u64, usize)> = None;
    for i in 0..rects.len().saturating_sub(1) {
        let a = rects[i];
        let b = rects[i + 1];
        if (a.y - b.y).abs() > 0.08 {
            continue;
        }
        let gap = b
            .start_ms
            .unwrap_or(0)
            .saturating_sub(a.end_ms.unwrap_or(u64::MAX));
        if best.is_none_or(|(bg, _)| gap < bg) {
            best = Some((gap, i));
        }
    }
    best.map(|(_, idx)| idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_short_pauses_and_drops_silent_scenes() {
        let times = [0, 5_000, 10_000, 15_000, 20_000, 25_000, 30_000, 35_000];
        let active: BTreeSet<usize> = [1, 2, 5, 6].into_iter().collect();
        let intervals = build_intervals(&active, &times, 40_000, MERGE_GAP_MS);
        assert_eq!(intervals.len(), 2);
        // Sample 0 (0ms) and samples 3,4 (15s, 20s) and sample 7 (35s) stay outside.
        assert!(intervals[0].0 > 0 && intervals[0].1 < 15_000);
        assert!(intervals[1].0 > 20_000 && intervals[1].1 < 35_000);
    }

    #[test]
    fn merges_gaps_under_six_seconds() {
        let times = [0, 2_000, 4_000, 6_000, 8_000, 10_000];
        let active: BTreeSet<usize> = [0, 1, 3, 4].into_iter().collect();
        let intervals = build_intervals(&active, &times, 12_000, MERGE_GAP_MS);
        assert_eq!(intervals.len(), 1);
        assert_eq!(intervals[0].0, 0);
        assert!(intervals[0].1 < 10_000);
    }

    #[test]
    fn computes_padded_bounds_cleanly() {
        let rects = vec![
            Rect::new(0.2, 0.84, 0.6, 0.06).unwrap(),
            Rect::new(0.25, 0.88, 0.5, 0.06).unwrap(),
        ];
        let b = bounds_of_rects(&rects, false).unwrap();
        assert!(b.x < 0.2 && b.y < 0.84);
        assert!(b.x + b.width > 0.8 && b.y + b.height > 0.94);
    }
}
