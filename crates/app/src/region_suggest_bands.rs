//! Band clustering, per-moment coverage-histogram bounds, multi-line merging,
//! watermark suppression, and scoring for smart subtitle region suggestion.

use crate::{Result, fail};
use nvsf_core::Rect;
use std::collections::BTreeSet;

const STATIC_LOGO_MAD: f32 = 14.0;
const BAND_VERTICAL_GAP: f64 = 0.055;
const MULTILINE_MERGE_GAP: f64 = 0.065;
const MAX_BAND_HEIGHT: f64 = 0.24;
const MAX_RETURNED_REGIONS: usize = 8;
const MAX_REAL_VIDEO_REGIONS: usize = 3;
const COVERAGE_BINS: usize = 200;
const Y_COVERAGE_FRAC: f64 = 0.25;

#[derive(Clone, Debug)]
pub(crate) struct DetectionSample {
    pub(crate) moment: usize,
    pub(crate) rect: Rect,
    pub(crate) sig: [u8; 64],
}

#[derive(Clone, Debug)]
pub(crate) struct Band {
    pub(crate) bounds: Rect,
    pub(crate) vertical: bool,
    pub(crate) moments: BTreeSet<usize>,
    pub(crate) sigs: Vec<(usize, [u8; 64])>,
    pub(crate) rects: Vec<Rect>,
    pub(crate) items: Vec<(usize, Rect)>,
    pub(crate) verify_samples: Vec<(usize, Rect)>,
}

fn mad(a: &[u8; 64], b: &[u8; 64]) -> f32 {
    let sum: u32 = a
        .iter()
        .zip(b.iter())
        .map(|(&x, &y)| u32::from(x.abs_diff(y)))
        .sum();
    sum as f32 / 64.0
}

fn is_corner_box(r: Rect) -> bool {
    let small = r.width < 0.30 && r.height < 0.22;
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let near_edge_x = cx < 0.26 || cx > 0.74;
    let near_edge_y = cy < 0.25 || cy > 0.82;
    small && near_edge_x && near_edge_y
}

fn is_watermark_candidate(r: Rect) -> bool {
    if is_corner_box(r) {
        return true;
    }
    // Static broadcast title banners and channel headers pinned along the top edge (any width).
    if r.y < 0.14 && r.height <= 0.16 {
        return true;
    }
    // Tall broadcast channel bugs tucked into upper-left/upper-right margins.
    let near_side = r.x < 0.08 || (r.x + r.width) > 0.92;
    r.width < 0.24 && r.height <= 0.38 && near_side && r.y < 0.36
}

fn is_tall_non_subtitle_blob(r: Rect) -> bool {
    r.height > 0.13 && r.width < 0.30
}

fn is_centered_line(r: Rect) -> bool {
    r.height <= 0.11 && r.height >= 0.022 && r.x <= 0.52 && (r.x + r.width) >= 0.48
}

fn box_iou_1d(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    let inter = (a1.min(b1) - a0.max(b0)).max(0.0);
    let min_len = (a1 - a0).min(b1 - b0).max(1e-6);
    inter / min_len
}

fn horizontal_overlap_ratio(a: Rect, b: Rect) -> f64 {
    let ix0 = a.x.max(b.x);
    let ix1 = (a.x + a.width).min(b.x + b.width);
    let inter = (ix1 - ix0).max(0.0);
    let min_w = a.width.min(b.width).max(1e-6);
    inter / min_w
}

fn overlap_min_area(a: Rect, b: Rect) -> f64 {
    let ix0 = a.x.max(b.x);
    let iy0 = a.y.max(b.y);
    let ix1 = (a.x + a.width).min(b.x + b.width);
    let iy1 = (a.y + a.height).min(b.y + b.height);
    let inter = (ix1 - ix0).max(0.0) * (iy1 - iy0).max(0.0);
    let min_area = (a.width * a.height).min(b.width * b.height).max(1e-6);
    inter / min_area
}

fn is_vertical_candidate(r: Rect) -> bool {
    let near_side = r.x <= 0.16 || (r.x + r.width) >= 0.84;
    r.height > r.width * 1.45 && r.height >= 0.18 && r.width <= 0.16 && near_side
}

fn union_rect(a: Rect, b: Rect) -> Result<Rect> {
    let l = a.x.min(b.x);
    let t = a.y.min(b.y);
    let r = (a.x + a.width).max(b.x + b.width);
    let bt = (a.y + a.height).max(b.y + b.height);
    Ok(Rect::new(l, t, r - l, bt - t)?)
}

fn filter_static_logos(samples: &[DetectionSample], num_moments: usize) -> Vec<DetectionSample> {
    if num_moments < 4 {
        return samples.to_vec();
    }
    samples
        .iter()
        .filter(|s| {
            if !is_watermark_candidate(s.rect) {
                return true;
            }
            let mut match_moments = BTreeSet::new();
            match_moments.insert(s.moment);
            for other in samples {
                if other.moment == s.moment {
                    continue;
                }
                let cy_ok = ((s.rect.y + s.rect.height * 0.5)
                    - (other.rect.y + other.rect.height * 0.5))
                    .abs()
                    < 0.06;
                let cx_ok = ((s.rect.x + s.rect.width * 0.5)
                    - (other.rect.x + other.rect.width * 0.5))
                    .abs()
                    < 0.08;
                if cy_ok && cx_ok && mad(&s.sig, &other.sig) < STATIC_LOGO_MAD {
                    match_moments.insert(other.moment);
                }
            }
            (match_moments.len() as f64) / (num_moments as f64) < 0.45
        })
        .cloned()
        .collect()
}

fn subtitle_sample_score(r: Rect) -> f64 {
    let h = r.height.max(0.015);
    let aspect = (r.width / h).min(14.0);
    let penalty = if h > 0.12 && r.width < 0.30 {
        0.05
    } else if h < 0.022 {
        0.10
    } else {
        1.0
    };
    penalty * r.width * aspect
}

fn pick_verify_samples(items: &[(usize, Rect)]) -> Vec<(usize, Rect)> {
    let mut ranked: Vec<(f64, usize, Rect)> = items
        .iter()
        .map(|&(m, r)| (subtitle_sample_score(r), m, r))
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out = Vec::new();
    let mut seen_moments = BTreeSet::new();
    for (_, m, r) in ranked {
        if seen_moments.insert(m) {
            out.push((m, r));
            if out.len() >= 2 {
                break;
            }
        }
    }
    out
}

fn coverage_bounds(items: &[(usize, Rect)], fallback: Rect, vertical: bool) -> Result<Rect> {
    if vertical {
        return Ok(fallback);
    }
    let normal: Vec<(usize, Rect)> = items
        .iter()
        .copied()
        .filter(|(_, r)| !is_tall_non_subtitle_blob(*r) && r.height >= 0.022)
        .collect();
    let work = if normal.len() >= 2 { &normal } else { items };
    let moments: BTreeSet<usize> = work.iter().map(|(m, _)| *m).collect();
    if moments.len() < 3 {
        return Ok(fallback);
    }
    let centered: Vec<(usize, Rect)> = work
        .iter()
        .copied()
        .filter(|(_, r)| is_centered_line(*r))
        .collect();
    let c_moments: BTreeSet<usize> = centered.iter().map(|(m, _)| *m).collect();
    let use_items = if c_moments.len() >= 3 {
        &centered
    } else {
        work
    };
    let n_use_moments: usize = use_items
        .iter()
        .map(|(m, _)| *m)
        .collect::<BTreeSet<_>>()
        .len();

    let mut y_cov: Vec<BTreeSet<usize>> = (0..COVERAGE_BINS).map(|_| BTreeSet::new()).collect();
    for &(m, r) in use_items {
        let y0 = ((r.y * COVERAGE_BINS as f64) as usize).min(COVERAGE_BINS - 1);
        let y1 = ((((r.y + r.height) * COVERAGE_BINS as f64) - 1e-6).max(0.0) as usize)
            .clamp(y0, COVERAGE_BINS - 1);
        for slot in &mut y_cov[y0..=y1] {
            slot.insert(m);
        }
    }
    let yc: Vec<usize> = y_cov.iter().map(BTreeSet::len).collect();
    let y_peak = yc.iter().copied().max().unwrap_or(0);
    if y_peak == 0 {
        return Ok(fallback);
    }
    let y_min = if y_peak >= 4 {
        ((y_peak as f64 * Y_COVERAGE_FRAC).round() as usize).max(2)
    } else {
        1
    };
    let mut y_rows: Vec<usize> = yc
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| (v >= y_min).then_some(i))
        .collect();
    if y_rows.is_empty() {
        y_rows = yc
            .iter()
            .enumerate()
            .filter_map(|(i, &v)| (v >= 1).then_some(i))
            .collect();
    }
    let mut best_group: Vec<usize> = Vec::new();
    let mut best_weight = 0usize;
    let mut cur = vec![y_rows[0]];
    for &idx in &y_rows[1..] {
        if idx.saturating_sub(*cur.last().unwrap_or(&idx)) <= 8 {
            cur.push(idx);
        } else {
            let weight: usize = cur.iter().map(|&i| yc[i]).sum();
            if weight > best_weight {
                best_weight = weight;
                best_group = std::mem::take(&mut cur);
            } else {
                cur.clear();
            }
            cur.push(idx);
        }
    }
    let tail_weight: usize = cur.iter().map(|&i| yc[i]).sum();
    if tail_weight > best_weight {
        best_group = cur;
    }
    let mut t = best_group[0] as f64 / COVERAGE_BINS as f64;
    let mut b = (*best_group.last().unwrap_or(&best_group[0]) + 1) as f64 / COVERAGE_BINS as f64;

    // On sparse tracks (<= 7 subtitled moments), keep adjacent wide centered lines so rare
    // two-line subtitles are not clipped, while dense tracks reject 1-frame diagram captions.
    if n_use_moments <= 7 {
        for &(_, r) in use_items {
            if r.width >= 0.32 && r.height <= 0.08 {
                let ry0 = r.y;
                let ry1 = r.y + r.height;
                let gap = (t - ry1).max(ry0 - b).max(0.0);
                if gap <= 0.04 && (b.max(ry1) - t.min(ry0)) <= 0.21 {
                    t = t.min(ry0);
                    b = b.max(ry1);
                }
            }
        }
    }

    let mut ov: Vec<Rect> = use_items
        .iter()
        .filter_map(|&(_, r)| (r.y + r.height >= t && r.y <= b && r.height <= 0.11).then_some(r))
        .collect();
    if ov.is_empty() {
        ov = work
            .iter()
            .filter_map(|&(_, r)| (r.y + r.height >= t && r.y <= b).then_some(r))
            .collect();
    }
    if ov.is_empty() {
        return Ok(fallback);
    }
    let l = ov.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
    let ri = ov
        .iter()
        .map(|r| r.x + r.width)
        .fold(f64::NEG_INFINITY, f64::max);
    if ri - l < 0.02 || b - t < 0.02 {
        return Ok(fallback);
    }
    Ok(Rect::new(l, t, ri - l, b - t)?)
}

fn cluster_bands(samples: &[DetectionSample]) -> Result<Vec<Band>> {
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| {
        a.rect
            .y
            .total_cmp(&b.rect.y)
            .then(a.rect.x.total_cmp(&b.rect.x))
    });
    let mut bands: Vec<Band> = Vec::new();
    for s in sorted {
        let vertical = is_vertical_candidate(s.rect);
        let matched = bands.iter_mut().find(|band| {
            if band.vertical != vertical {
                return false;
            }
            if vertical {
                box_iou_1d(
                    band.bounds.x,
                    band.bounds.x + band.bounds.width,
                    s.rect.x,
                    s.rect.x + s.rect.width,
                ) >= 0.35
            } else {
                if is_tall_non_subtitle_blob(s.rect)
                    && band
                        .items
                        .iter()
                        .any(|(_, r)| !is_tall_non_subtitle_blob(*r))
                {
                    return false;
                }
                let by0 = band.bounds.y;
                let by1 = band.bounds.y + band.bounds.height;
                let sy0 = s.rect.y;
                let sy1 = s.rect.y + s.rect.height;
                let y_gap = (sy0 - by1).max(by0 - sy1).max(0.0);
                let bx0 = band.bounds.x;
                let bx1 = band.bounds.x + band.bounds.width;
                let sx0 = s.rect.x;
                let sx1 = s.rect.x + s.rect.width;
                let x_gap = (sx0 - bx1).max(bx0 - sx1).max(0.0);
                let same_moment = band.moments.contains(&s.moment);
                let cy = (by0.min(sy0) + by1.max(sy1)) * 0.5;
                let in_subtitle_zone = cy >= 0.62 || cy <= 0.22;
                let max_x_gap = if same_moment {
                    0.10
                } else if in_subtitle_zone {
                    0.24
                } else {
                    0.08
                };
                y_gap <= BAND_VERTICAL_GAP
                    && x_gap <= max_x_gap
                    && (by1.max(sy1) - by0.min(sy0)) <= MAX_BAND_HEIGHT
            }
        });
        if let Some(band) = matched {
            band.bounds = union_rect(band.bounds, s.rect)?;
            band.moments.insert(s.moment);
            band.sigs.push((s.moment, s.sig));
            band.rects.push(s.rect);
            band.items.push((s.moment, s.rect));
        } else {
            let mut moments = BTreeSet::new();
            moments.insert(s.moment);
            bands.push(Band {
                bounds: s.rect,
                vertical,
                moments,
                sigs: vec![(s.moment, s.sig)],
                rects: vec![s.rect],
                items: vec![(s.moment, s.rect)],
                verify_samples: Vec::new(),
            });
        }
    }

    for band in &mut bands {
        band.bounds = coverage_bounds(&band.items, band.bounds, band.vertical)?;
    }

    // Merge vertically adjacent horizontal subtitle bands in the lower zone so 2-line tracks
    // split during initial y-sorted clustering recombine into a single box before scoring.
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..bands.len() {
            if bands[i].vertical {
                continue;
            }
            let a = bands[i].bounds;
            if a.y + a.height * 0.5 < 0.62 || is_tall_non_subtitle_blob(a) {
                continue;
            }
            for j in (i + 1)..bands.len() {
                if bands[j].vertical {
                    continue;
                }
                let b = bands[j].bounds;
                if b.y + b.height * 0.5 < 0.62 || is_tall_non_subtitle_blob(b) {
                    continue;
                }
                let y_gap = (b.y - (a.y + a.height))
                    .max(a.y - (b.y + b.height))
                    .max(0.0);
                let comb_h = (a.y + a.height).max(b.y + b.height) - a.y.min(b.y);
                if y_gap <= MULTILINE_MERGE_GAP
                    && horizontal_overlap_ratio(a, b) >= 0.40
                    && comb_h <= MAX_BAND_HEIGHT
                {
                    let other = bands.remove(j);
                    let union = union_rect(a, other.bounds)?;
                    bands[i].items.extend(other.items);
                    bands[i].rects.extend(other.rects);
                    bands[i].sigs.extend(other.sigs);
                    bands[i].moments.extend(other.moments);
                    bands[i].bounds = coverage_bounds(&bands[i].items, union, false)?;
                    merged = true;
                    break 'outer;
                }
            }
        }
    }

    for band in &mut bands {
        band.verify_samples = pick_verify_samples(&band.items);
    }
    Ok(bands)
}

fn band_change_ratio(band: &Band) -> f64 {
    let mut pairs = 0usize;
    let mut changed = 0usize;
    for i in 0..band.sigs.len() {
        for j in (i + 1)..band.sigs.len() {
            if band.sigs[i].0 != band.sigs[j].0 {
                pairs += 1;
                if mad(&band.sigs[i].1, &band.sigs[j].1) >= 8.0 {
                    changed += 1;
                }
            }
        }
    }
    if pairs > 0 {
        changed as f64 / pairs as f64
    } else {
        0.5
    }
}

fn score_band(band: &Band, num_moments: usize) -> f64 {
    let freq = band.moments.len() as f64 / num_moments.max(1) as f64;
    let r = band.bounds;
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let max_w = band
        .rects
        .iter()
        .map(|item| item.width)
        .fold(0.0_f64, f64::max);
    let change_ratio = band_change_ratio(band);

    let width_score = if band.vertical {
        1.15
    } else if max_w >= 0.30 {
        1.4
    } else if max_w >= 0.14 {
        1.0
    } else {
        0.55
    };
    let center_score = if band.vertical {
        1.15
    } else {
        (1.0 - (cx - 0.5).abs() * 1.45).max(0.35)
    };
    let zone_score = if band.vertical {
        1.2
    } else if cy >= 0.84 {
        1.85
    } else if cy >= 0.78 {
        1.75
    } else if cy >= 0.68 {
        1.35
    } else if cy >= 0.58 {
        0.70
    } else if cy <= 0.20 {
        0.95
    } else {
        0.25
    };
    let height_score = if r.height <= 0.18 {
        1.25
    } else if r.height <= 0.24 {
        0.90
    } else {
        0.45
    };

    freq * 3.5
        * width_score
        * center_score
        * zone_score
        * height_score
        * (0.50 + 0.50 * change_ratio)
}

fn pad_band(r: Rect, vertical: bool) -> Result<Rect> {
    let (px, py) = if vertical {
        (0.015, 0.022)
    } else {
        (0.015, 0.012)
    };
    let left = (r.x - px).max(0.0);
    let top = (r.y - py).max(0.0);
    let right = (r.x + r.width + px).min(1.0);
    let bottom = (r.y + r.height + py).min(1.0);
    Ok(Rect::new(left, top, right - left, bottom - top)?)
}

pub(crate) fn rank_bands(
    samples: &[DetectionSample],
    num_moments: usize,
) -> Result<Vec<(f64, Band)>> {
    let cleaned = filter_static_logos(samples, num_moments);
    let use_samples = if cleaned.is_empty() && num_moments <= 3 {
        samples
    } else {
        &cleaned
    };
    let bands = cluster_bands(use_samples)?;
    let mut scored: Vec<(f64, Band)> = bands
        .into_iter()
        .filter(|b| !b.moments.is_empty() && (b.vertical || b.bounds.width >= 0.025))
        .map(|b| (score_band(&b, num_moments), b))
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(scored)
}

pub(crate) fn select_final_regions(
    chosen: Vec<(f64, &Band)>,
    num_frames: usize,
    is_short_witness: bool,
) -> Result<Vec<Rect>> {
    if chosen.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }
    let top_score = chosen[0].0;
    let max_out = if is_short_witness {
        MAX_RETURNED_REGIONS
    } else {
        MAX_REAL_VIDEO_REGIONS
    };
    let mut kept: Vec<(Rect, bool)> = Vec::new();
    for (idx, (score, band)) in chosen.into_iter().enumerate() {
        if kept.len() >= max_out {
            break;
        }
        let candidate = pad_band(band.bounds, band.vertical)?;
        if kept.iter().any(|(existing, vert)| {
            *vert == band.vertical && overlap_min_area(*existing, candidate) >= 0.35
        }) {
            continue;
        }
        if idx > 0 {
            let freq = band.moments.len() as f64 / num_frames.max(1) as f64;
            let admit = if is_short_witness {
                let persistent_non_corner =
                    !is_corner_box(band.bounds) && band.moments.len() >= 2 && freq >= 0.50;
                let strong_secondary = band.moments.len() >= 2 && score >= top_score * 0.40;
                persistent_non_corner || strong_secondary
            } else {
                let cx = band.bounds.x + band.bounds.width * 0.5;
                let cy = band.bounds.y + band.bounds.height * 0.5;
                let in_mid_clutter = !band.vertical && cy > 0.22 && cy < 0.74;
                let off_center = !band.vertical && (cx - 0.5).abs() > 0.16;
                let stacked_lower_band = !band.vertical
                    && cy > 0.62
                    && kept.iter().any(|(existing, vert)| {
                        let ecy = existing.y + existing.height * 0.5;
                        !*vert
                            && ecy > 0.62
                            && horizontal_overlap_ratio(*existing, candidate) >= 0.40
                    });
                !is_watermark_candidate(band.bounds)
                    && !in_mid_clutter
                    && !off_center
                    && !stacked_lower_band
                    && band.moments.len() >= 3
                    && band_change_ratio(band) >= 0.40
                    && score >= top_score * 0.55
            };
            if !admit {
                continue;
            }
        }
        kept.push((candidate, band.vertical));
    }
    if kept.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }
    let mut out: Vec<Rect> = kept.into_iter().map(|(r, _)| r).collect();
    out.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(moment: usize, x: f64, y: f64, w: f64, h: f64, val: u8) -> DetectionSample {
        DetectionSample {
            moment,
            rect: Rect::new(x, y, w, h).expect("rect"),
            sig: [val; 64],
        }
    }

    #[test]
    fn rejects_static_corner_and_tall_upper_watermark() {
        let mut samples = Vec::new();
        for m in 0..8 {
            samples.push(sample(m, 0.80, 0.05, 0.14, 0.29, 200));
            samples.push(sample(m, 0.02, 0.03, 0.12, 0.08, 190));
        }
        for (idx, m) in [0, 1, 3, 4, 6, 7].into_iter().enumerate() {
            samples.push(sample(m, 0.18, 0.80, 0.64, 0.08, (idx as u8) * 35));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        assert!(!ranked.is_empty());
        let top = ranked[0].1.bounds;
        assert!(top.y >= 0.75, "expected bottom subtitle band, got {top:?}");
        assert!(top.width >= 0.50);
    }

    #[test]
    fn detects_vertical_side_subtitle_column() {
        let mut samples = Vec::new();
        for (idx, m) in [0, 2, 4, 6].into_iter().enumerate() {
            samples.push(sample(m, 0.88, 0.18, 0.06, 0.52, (idx as u8) * 50));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        assert!(ranked[0].1.vertical);
    }

    #[test]
    fn preserves_three_disconnected_locations_without_collapsing_middle_pair() {
        let mut samples = Vec::new();
        for m in 0..3 {
            samples.push(sample(m, 0.06, 0.40, 0.12, 0.09, 180));
            samples.push(sample(m, 0.62, 0.40, 0.13, 0.09, 180));
            samples.push(sample(m, 0.40, 0.79, 0.06, 0.09, 180));
        }
        let ranked = rank_bands(&samples, 3).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let final_regions = select_final_regions(chosen, 3, true).expect("final");
        assert_eq!(final_regions.len(), 3, "got {final_regions:?}");
        for region in &final_regions {
            let covers_left = region.x <= 78.0 / 640.0 && region.x + region.width >= 78.0 / 640.0;
            let covers_right =
                region.x <= 445.0 / 640.0 && region.x + region.width >= 445.0 / 640.0;
            assert!(!(covers_left && covers_right), "collapsed: {region:?}");
        }
    }

    #[test]
    fn coverage_bounds_ignore_height_outlier_on_real_videos() {
        let mut samples = Vec::new();
        for (idx, m) in (0..7).enumerate() {
            samples.push(sample(m, 0.20, 0.82, 0.60, 0.07, (idx as u8) * 30));
        }
        samples.push(sample(7, 0.14, 0.70, 0.72, 0.22, 240));
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let b = ranked[0].1.bounds;
        assert!(b.height <= 0.12, "expected tight band, got {b:?}");
        assert!(b.y >= 0.78, "expected y near 0.82, got {b:?}");
    }

    #[test]
    fn real_video_mode_suppresses_weak_or_overlapping_secondary_bands() {
        let mut samples = Vec::new();
        for (idx, m) in (0..8).enumerate() {
            samples.push(sample(m, 0.16, 0.80, 0.68, 0.09, (idx as u8) * 31));
        }
        for m in 0..3 {
            samples.push(sample(m, 0.40, 0.45, 0.18, 0.07, 150));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 8, false).expect("real");
        assert_eq!(out.len(), 1, "got {out:?}");
    }

    #[test]
    fn rejects_wide_static_top_banners_and_mid_right_clutter() {
        let mut samples = Vec::new();
        for m in 0..8 {
            samples.push(sample(m, 0.58, 0.07, 0.38, 0.08, 195));
            samples.push(sample(m, 0.25, 0.02, 0.74, 0.07, 190));
        }
        for (idx, m) in [0, 2, 4, 6].into_iter().enumerate() {
            samples.push(sample(m, 0.38, 0.58, 0.61, 0.16, 40 + (idx as u8) * 35));
        }
        for (idx, m) in (0..8).enumerate() {
            samples.push(sample(m, 0.08, 0.82, 0.74, 0.12, (idx as u8) * 29));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 8, false).expect("final");
        assert_eq!(out.len(), 1, "got {out:?}");
        assert!(out[0].y >= 0.78, "unexpected top y: {:?}", out[0]);
    }

    #[test]
    fn lower_third_persian_subtitle_beats_mid_low_noise() {
        let mut samples = Vec::new();
        for (idx, m) in [0, 1, 2, 3].into_iter().enumerate() {
            samples.push(sample(m, 0.22, 0.74, 0.55, 0.08, 60 + (idx as u8) * 35));
        }
        for (idx, m) in [0, 2, 4, 6].into_iter().enumerate() {
            samples.push(sample(m, 0.20, 0.89, 0.60, 0.08, 10 + (idx as u8) * 40));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 8, false).expect("final");
        assert_eq!(out.len(), 1, "got {out:?}");
        assert!(out[0].y >= 0.86, "unexpected top y: {:?}", out[0]);
    }

    #[test]
    fn two_line_bottom_subtitle_merges_into_one_box() {
        let mut samples = Vec::new();
        for (idx, m) in (0..8).enumerate() {
            samples.push(sample(m, 0.25, 0.83, 0.50, 0.05, (idx as u8) * 30));
        }
        for (idx, m) in [1, 2, 4, 6].into_iter().enumerate() {
            samples.push(sample(m, 0.25, 0.90, 0.48, 0.05, 10 + (idx as u8) * 25));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 8, false).expect("final");
        assert_eq!(out.len(), 1, "got {out:?}");
        assert!(out[0].y <= 0.84, "top too low: {:?}", out[0]);
        assert!(
            out[0].y + out[0].height >= 0.94,
            "bottom clipped line 2: {:?}",
            out[0]
        );
    }

    #[test]
    fn low_edge_persian_subtitle_ignores_stray_tall_blob() {
        let mut samples = Vec::new();
        for (idx, m) in [1, 2, 3, 4, 5, 8, 9, 10].into_iter().enumerate() {
            samples.push(sample(m, 0.29, 0.91, 0.42, 0.05, (idx as u8) * 33));
        }
        for (idx, m) in [3, 4, 9, 13].into_iter().enumerate() {
            samples.push(sample(m, 0.25, 0.84, 0.50, 0.05, 5 + (idx as u8) * 37));
        }
        samples.push(sample(15, 0.44, 0.77, 0.12, 0.21, 200));
        let ranked = rank_bands(&samples, 16).expect("ranked");
        assert_ne!(ranked[0].1.verify_samples[0].0, 15);
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 16, false).expect("final");
        assert_eq!(out.len(), 1, "got {out:?}");
        assert!(out[0].y >= 0.81, "top too high: {:?}", out[0]);
        assert!(
            out[0].y + out[0].height >= 0.95,
            "bottom clipped: {:?}",
            out[0]
        );
    }

    #[test]
    fn coverage_bounds_and_cluster_bands_handle_sparse_and_separated_groups() {
        let fb = Rect::new(0.1, 0.8, 0.8, 0.1).unwrap();
        assert_eq!(coverage_bounds(&[], fb, false).unwrap(), fb);
        let items = vec![
            (0, Rect::new(0.2, 0.10, 0.5, 0.04).unwrap()),
            (1, Rect::new(0.2, 0.80, 0.5, 0.05).unwrap()),
            (2, Rect::new(0.2, 0.81, 0.5, 0.05).unwrap()),
            (3, Rect::new(0.2, 0.80, 0.5, 0.05).unwrap()),
            (4, Rect::new(0.2, 0.82, 0.5, 0.05).unwrap()),
        ];
        assert!(coverage_bounds(&items, fb, false).unwrap().y >= 0.70);
        let v = vec![(0, Rect::new(0.88, 0.2, 0.06, 0.5).unwrap())];
        assert!(coverage_bounds(&v, fb, true).unwrap().height > 0.4);
        let mut s = Vec::new();
        for (i, m) in (0..6).enumerate() {
            s.push(sample(m, 0.20, 0.78, 0.60, 0.045, (i as u8) * 35));
            s.push(sample(m, 0.22, 0.86, 0.56, 0.045, (i as u8) * 40 + 10));
        }
        let merged = rank_bands(&s, 6).unwrap();
        assert_eq!(merged.len(), 1);
        assert!(merged[0].1.bounds.height <= MAX_BAND_HEIGHT);
    }
}
