//! High-accuracy multi-frame subtitle region suggestion.
//!
//! Combines stratified sampling across 5%..95% of the video, static corner and
//! tall broadcast watermark rejection via 8x8 luma signatures, horizontal and
//! vertical subtitle band clustering with trimmed percentile bounds (p10..p90),
//! overlapping-band NMS, temporal content-change scoring, dialogue zone priors,
//! and lightweight OCR verification on the top candidate crops.

use crate::{Paths, Result, fail, inference::Ocr, media};
use image::{RgbImage, imageops};
use nvsf_core::Rect;
use std::path::Path;
use std::time::{Duration, Instant};

const SAMPLE_FRACTIONS: [u64; 16] = [
    5, 11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 71, 77, 83, 89, 95,
];
const SIG_GRID: u32 = 8;
const STATIC_LOGO_MAD: f32 = 14.0;
const BAND_VERTICAL_GAP: f64 = 0.055;
const MAX_BAND_HEIGHT: f64 = 0.24;
const MAX_RETURNED_REGIONS: usize = 8;
const MAX_REAL_VIDEO_REGIONS: usize = 3;
const SHORT_WITNESS_MS: u64 = 2_500;
const MAX_DETECT_WIDTH: u32 = 720;
const DETECT_BUDGET: Duration = Duration::from_secs(34);
const TOTAL_BUDGET: Duration = Duration::from_secs(44);

#[derive(Clone, Debug)]
pub(crate) struct DetectionSample {
    pub(crate) moment: usize,
    pub(crate) rect: Rect,
    pub(crate) sig: [u8; 64],
}

#[derive(Clone, Debug)]
pub(crate) struct Band {
    bounds: Rect,
    vertical: bool,
    moments: std::collections::BTreeSet<usize>,
    sigs: Vec<(usize, [u8; 64])>,
    rects: Vec<Rect>,
    best_sample: Option<(usize, Rect)>,
}

fn luma_sig_8x8(img: &RgbImage, rect: Rect) -> [u8; 64] {
    let mut out = [0u8; 64];
    let Ok((x, y, w, h)) = rect.pixels(img.width(), img.height()) else {
        return out;
    };
    let crop = imageops::crop_imm(img, x, y, w, h).to_image();
    let small = imageops::resize(&crop, SIG_GRID, SIG_GRID, imageops::FilterType::Triangle);
    for (i, rgb) in small
        .as_raw()
        .as_chunks::<3>()
        .0
        .iter()
        .take(64)
        .enumerate()
    {
        let l = (0.299 * f32::from(rgb[0]) + 0.587 * f32::from(rgb[1]) + 0.114 * f32::from(rgb[2]))
            .round()
            .clamp(0.0, 255.0) as u8;
        out[i] = l;
    }
    out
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
            let mut match_moments = std::collections::BTreeSet::new();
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

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn trimmed_bounds(rects: &[Rect], fallback: Rect, vertical: bool) -> Result<Rect> {
    if vertical || rects.len() < 5 {
        return Ok(fallback);
    }
    let mut lefts: Vec<f64> = rects.iter().map(|r| r.x).collect();
    let mut rights: Vec<f64> = rects.iter().map(|r| r.x + r.width).collect();
    let mut tops: Vec<f64> = rects.iter().map(|r| r.y).collect();
    let mut bottoms: Vec<f64> = rects.iter().map(|r| r.y + r.height).collect();
    lefts.sort_by(f64::total_cmp);
    rights.sort_by(f64::total_cmp);
    tops.sort_by(f64::total_cmp);
    bottoms.sort_by(f64::total_cmp);
    let l = percentile_sorted(&lefts, 0.10).clamp(0.0, 0.98);
    let r = percentile_sorted(&rights, 0.90).clamp(l + 0.02, 1.0);
    let t = percentile_sorted(&tops, 0.10).clamp(0.0, 0.98);
    let b = percentile_sorted(&bottoms, 0.90).clamp(t + 0.02, 1.0);
    Ok(Rect::new(l, t, r - l, b - t)?)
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
            let next_bounds = union_rect(band.bounds, s.rect)?;
            band.bounds = next_bounds;
            band.moments.insert(s.moment);
            band.sigs.push((s.moment, s.sig));
            band.rects.push(s.rect);
            let better = band
                .best_sample
                .is_none_or(|(_, r)| s.rect.width * s.rect.height > r.width * r.height);
            if better {
                band.best_sample = Some((s.moment, s.rect));
            }
        } else {
            let mut moments = std::collections::BTreeSet::new();
            moments.insert(s.moment);
            bands.push(Band {
                bounds: s.rect,
                vertical,
                moments,
                sigs: vec![(s.moment, s.sig)],
                rects: vec![s.rect],
                best_sample: Some((s.moment, s.rect)),
            });
        }
    }
    for band in &mut bands {
        band.bounds = trimmed_bounds(&band.rects, band.bounds, band.vertical)?;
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
        let half_pad = if r.width < 0.72 { 0.03 } else { 0.015 };
        (half_pad, 0.014)
    };
    let left = (r.x - px).max(0.0);
    let top = (r.y - py).max(0.0);
    let right = (r.x + r.width + px).min(1.0);
    let bottom = (r.y + r.height + py).min(1.0);
    Ok(Rect::new(left, top, right - left, bottom - top)?)
}

fn is_readable_subtitle_text(text: &str) -> bool {
    let letters: usize = text.chars().filter(|c| c.is_alphanumeric()).count();
    letters >= 2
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

fn select_final_regions(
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
        // Overlapping-band NMS: suppress lower-ranked duplicate boxes on the same orientation.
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

fn downscale_for_detect(frame: &RgbImage) -> std::borrow::Cow<'_, RgbImage> {
    if frame.width() <= MAX_DETECT_WIDTH {
        return std::borrow::Cow::Borrowed(frame);
    }
    let scale = f64::from(MAX_DETECT_WIDTH) / f64::from(frame.width());
    let new_h = (f64::from(frame.height()) * scale).round().max(1.0) as u32;
    std::borrow::Cow::Owned(imageops::resize(
        frame,
        MAX_DETECT_WIDTH,
        new_h,
        imageops::FilterType::Triangle,
    ))
}

pub fn suggest_smart(
    paths: &Paths,
    input: &Path,
    language: &str,
    rotation_deg: f64,
) -> Result<Vec<Rect>> {
    let started = Instant::now();
    let runtime = media::MediaRuntime::load(paths)?;
    let info = runtime.probe(input)?;
    let duration = info.duration_ms.unwrap_or(10_000);
    let is_short_witness = duration <= SHORT_WITNESS_MS;
    let mut ocr = Ocr::new(paths, language, "auto", 2, false)?;
    let mut sampled_times = std::collections::BTreeSet::new();
    let mut frames: Vec<RgbImage> = Vec::new();
    let mut samples: Vec<DetectionSample> = Vec::new();

    for fraction in SAMPLE_FRACTIONS {
        if frames.len() >= 4 && started.elapsed() >= DETECT_BUDGET {
            break;
        }
        let at = duration.saturating_mul(fraction) / 100;
        if !sampled_times.insert(at) {
            continue;
        }
        let Ok(raw_frame) = runtime.preview(input, at) else {
            continue;
        };
        let frame = if rotation_deg.abs() > 0.05 {
            crate::preprocessing::rotate_image(&raw_frame, rotation_deg)
        } else {
            raw_frame
        };
        let detect_img = downscale_for_detect(&frame);
        let moment = frames.len();
        let boxes = ocr.detect(&detect_img)?;
        let dw = f64::from(detect_img.width().max(1));
        let dh = f64::from(detect_img.height().max(1));
        for (x, y, w, h) in boxes {
            if let Ok(rect) = Rect::new(
                f64::from(x) / dw,
                f64::from(y) / dh,
                f64::from(w) / dw,
                f64::from(h) / dh,
            ) {
                let sig = luma_sig_8x8(&detect_img, rect);
                samples.push(DetectionSample { moment, rect, sig });
            }
        }
        frames.push(frame);
    }

    if frames.is_empty() {
        return Err(fail(
            "No source frames available for region suggestions; select regions manually",
        ));
    }
    if samples.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }

    let ranked = rank_bands(&samples, frames.len())?;
    if ranked.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }

    // Verify top candidates with lightweight OCR to reject non-text shapes/walls.
    let mut verified = Vec::new();
    for (score, band) in ranked.iter().take(4) {
        if started.elapsed() >= TOTAL_BUDGET {
            break;
        }
        let Some((m_idx, sample_rect)) = band.best_sample else {
            continue;
        };
        let Some(frame) = frames.get(m_idx) else {
            continue;
        };
        let Ok(crop) = crate::preprocessing::region_crop(frame, sample_rect, &[], false) else {
            continue;
        };
        if let Ok(rec) = ocr.recognize(&crop)
            && rec.confidence.unwrap_or(0.0) >= 0.45
            && is_readable_subtitle_text(&rec.text)
        {
            verified.push((
                *score * (0.7 + 0.3 * f64::from(rec.confidence.unwrap_or(0.45))),
                band,
            ));
        }
    }
    verified.sort_by(|a, b| b.0.total_cmp(&a.0));

    let chosen: Vec<(f64, &Band)> = if !verified.is_empty() {
        verified
    } else {
        ranked.iter().map(|(s, b)| (*s, b)).collect()
    };

    select_final_regions(chosen, frames.len(), is_short_witness)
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
        // Tall top-right channel watermark across all 8 frames (like broadcast TV bug).
        for m in 0..8 {
            samples.push(sample(m, 0.80, 0.05, 0.14, 0.29, 200));
        }
        // Small top-left corner logo.
        for m in 0..8 {
            samples.push(sample(m, 0.02, 0.03, 0.12, 0.08, 190));
        }
        // Real changing bottom subtitles across 6 frames.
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
        assert_eq!(
            final_regions.len(),
            3,
            "expected 3 separate bands, got {final_regions:?}"
        );
        for region in &final_regions {
            let covers_left = region.x <= 78.0 / 640.0 && region.x + region.width >= 78.0 / 640.0;
            let covers_right =
                region.x <= 445.0 / 640.0 && region.x + region.width >= 445.0 / 640.0;
            assert!(
                !(covers_left && covers_right),
                "collapsed separated middle pair: {region:?}"
            );
        }
    }

    #[test]
    fn trimmed_bounds_ignore_height_outlier_on_real_videos() {
        let mut samples = Vec::new();
        for (idx, m) in (0..7).enumerate() {
            samples.push(sample(m, 0.20, 0.82, 0.60, 0.07, (idx as u8) * 30));
        }
        // Single noisy outlier taller than regular subtitles.
        samples.push(sample(7, 0.14, 0.70, 0.72, 0.22, 240));
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let b = ranked[0].1.bounds;
        assert!(b.height <= 0.12, "expected tight trimmed band, got {b:?}");
        assert!(b.y >= 0.78, "expected y near 0.82, got {b:?}");
    }

    #[test]
    fn real_video_mode_suppresses_weak_or_overlapping_secondary_bands() {
        let mut samples = Vec::new();
        for (idx, m) in (0..8).enumerate() {
            samples.push(sample(m, 0.16, 0.80, 0.68, 0.09, (idx as u8) * 31));
        }
        // Weak static secondary sign that should be suppressed in real-video mode.
        for m in 0..3 {
            samples.push(sample(m, 0.40, 0.45, 0.18, 0.07, 150));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 8, false).expect("real");
        assert_eq!(
            out.len(),
            1,
            "expected single tight subtitle band, got {out:?}"
        );
    }

    #[test]
    fn rejects_wide_static_top_banners_and_mid_right_clutter() {
        let mut samples = Vec::new();
        // Static wide top-right show banner (like New Dotch) and full-width header (like 997f).
        for m in 0..8 {
            samples.push(sample(m, 0.58, 0.07, 0.38, 0.08, 195));
            samples.push(sample(m, 0.25, 0.02, 0.74, 0.07, 190));
        }
        // Off-center mid-low background clutter (like main.mp4 waterfall/table).
        for (idx, m) in [0, 2, 4, 6].into_iter().enumerate() {
            samples.push(sample(m, 0.38, 0.58, 0.61, 0.16, 40 + (idx as u8) * 35));
        }
        // Real changing centered bottom subtitles.
        for (idx, m) in (0..8).enumerate() {
            samples.push(sample(m, 0.08, 0.82, 0.74, 0.12, (idx as u8) * 29));
        }
        let ranked = rank_bands(&samples, 8).expect("ranked");
        let chosen: Vec<(f64, &Band)> = ranked.iter().map(|(s, b)| (*s, b)).collect();
        let out = select_final_regions(chosen, 8, false).expect("final");
        assert_eq!(
            out.len(),
            1,
            "expected only bottom subtitle band, got {out:?}"
        );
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
        assert_eq!(
            out.len(),
            1,
            "expected single bottom subtitle band, got {out:?}"
        );
        assert!(
            out[0].y >= 0.86,
            "expected thin bottom line around 0.89, got {:?}",
            out[0]
        );
    }
}
