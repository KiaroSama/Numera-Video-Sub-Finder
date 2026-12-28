//! High-accuracy multi-frame subtitle region suggestion.
//!
//! Combines stratified sampling across 5%..95% of the video, static corner
//! watermark/logo rejection via 8x8 luma signatures, horizontal & vertical
//! subtitle band clustering, temporal content-change scoring, dialogue zone
//! priors, and lightweight OCR verification on the top candidate crops.

use crate::{Paths, Result, fail, inference::Ocr, media};
use image::{RgbImage, imageops};
use nvsf_core::Rect;
use std::path::Path;

const SAMPLE_FRACTIONS: [u64; 16] = [
    5, 11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 71, 77, 83, 89, 95,
];
const SIG_GRID: u32 = 8;
const STATIC_LOGO_MAD: f32 = 7.0;
const BAND_VERTICAL_GAP: f64 = 0.085;
const MIN_BAND_WIDTH: f64 = 0.14;
const MAX_RETURNED_REGIONS: usize = 8;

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
    widths: Vec<f64>,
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
    let small = r.width < 0.28 && r.height < 0.18;
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let near_edge_x = cx < 0.24 || cx > 0.76;
    let near_edge_y = cy < 0.20 || cy > 0.85;
    small && near_edge_x && near_edge_y
}

fn box_iou_1d(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    let inter = (a1.min(b1) - a0.max(b0)).max(0.0);
    let min_len = (a1 - a0).min(b1 - b0).max(1e-6);
    inter / min_len
}

fn filter_static_logos(samples: &[DetectionSample], num_moments: usize) -> Vec<DetectionSample> {
    if num_moments < 4 {
        return samples.to_vec();
    }
    samples
        .iter()
        .filter(|s| {
            if !is_corner_box(s.rect) {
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
                    < 0.05;
                let cx_ok = ((s.rect.x + s.rect.width * 0.5)
                    - (other.rect.x + other.rect.width * 0.5))
                    .abs()
                    < 0.06;
                if cy_ok && cx_ok && mad(&s.sig, &other.sig) < STATIC_LOGO_MAD {
                    match_moments.insert(other.moment);
                }
            }
            (match_moments.len() as f64) / (num_moments as f64) < 0.55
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
                    && (by1.max(sy1) - by0.min(sy0)) <= 0.28
            }
        });
        if let Some(band) = matched {
            let next_bounds = union_rect(band.bounds, s.rect)?;
            band.bounds = next_bounds;
            band.moments.insert(s.moment);
            band.sigs.push((s.moment, s.sig));
            band.widths.push(s.rect.width);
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
                widths: vec![s.rect.width],
                best_sample: Some((s.moment, s.rect)),
            });
        }
    }
    Ok(bands)
}

fn score_band(band: &Band, num_moments: usize) -> f64 {
    let freq = band.moments.len() as f64 / num_moments.max(1) as f64;
    let r = band.bounds;
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let max_w = band.widths.iter().copied().fold(0.0_f64, f64::max);

    // Temporal change bonus: subtitles change text across frames; static signs don't.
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
    let change_ratio = if pairs > 0 {
        changed as f64 / pairs as f64
    } else {
        0.5
    };

    if band.vertical {
        let edge_bonus = if cx <= 0.16 || cx >= 0.84 { 1.4 } else { 0.8 };
        return freq * 3.0 * edge_bonus * (0.6 + 0.4 * change_ratio);
    }

    // Penalize narrow corner clutter and mid-frame background textures.
    let width_score = if max_w >= 0.28 {
        1.3
    } else if max_w >= MIN_BAND_WIDTH {
        0.85
    } else {
        0.25
    };
    let center_dist = (cx - 0.5).abs();
    let center_score = (1.0 - center_dist * 1.4).max(0.25);
    let zone_score = if cy >= 0.72 {
        2.0
    } else if cy >= 0.62 {
        1.45
    } else if cy <= 0.22 {
        1.15
    } else {
        0.35
    };
    // Prefer tight dialogue bands over massive full-screen envelopes.
    let height_score = if r.height <= 0.22 {
        1.2
    } else if r.height <= 0.28 {
        0.85
    } else {
        0.45
    };

    freq * 3.5
        * width_score
        * center_score
        * zone_score
        * height_score
        * (0.55 + 0.45 * change_ratio)
}

fn pad_band(r: Rect, vertical: bool) -> Result<Rect> {
    let (px, py) = if vertical {
        (0.015, 0.025)
    } else {
        // Horizontal subtitle bands span slightly wider so longer dialogue lines fit cleanly.
        let half_pad = if r.width < 0.72 { 0.04 } else { 0.02 };
        (half_pad, 0.02)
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
    let use_samples = if cleaned.is_empty() {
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

pub fn suggest_smart(
    paths: &Paths,
    input: &Path,
    language: &str,
    rotation_deg: f64,
) -> Result<Vec<Rect>> {
    let runtime = media::MediaRuntime::load(paths)?;
    let info = runtime.probe(input)?;
    let duration = info.duration_ms.unwrap_or(10_000);
    let mut ocr = Ocr::new(paths, language, "auto", 2, false)?;
    let mut sampled_times = std::collections::BTreeSet::new();
    let mut frames: Vec<RgbImage> = Vec::new();
    let mut samples: Vec<DetectionSample> = Vec::new();

    for fraction in SAMPLE_FRACTIONS {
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
        let moment = frames.len();
        let boxes = ocr.detect(&frame)?;
        for (x, y, w, h) in boxes {
            if let Ok(rect) = Rect::new(
                x as f64 / frame.width() as f64,
                y as f64 / frame.height() as f64,
                w as f64 / frame.width() as f64,
                h as f64 / frame.height() as f64,
            ) {
                let sig = luma_sig_8x8(&frame, rect);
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
    for (score, band) in ranked.iter().take(8) {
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

    let top_score = chosen[0].0;
    let num_frames = frames.len().max(1);
    let mut out = Vec::new();
    for (idx, (score, band)) in chosen.into_iter().take(MAX_RETURNED_REGIONS).enumerate() {
        if idx > 0 {
            let freq = band.moments.len() as f64 / num_frames as f64;
            let persistent_non_corner =
                !is_corner_box(band.bounds) && band.moments.len() >= 2 && freq >= 0.50;
            let strong_secondary = band.moments.len() >= 2 && score >= top_score * 0.40;
            if !persistent_non_corner && !strong_secondary {
                continue;
            }
        }
        out.push(pad_band(band.bounds, band.vertical)?);
    }

    if out.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }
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
    fn rejects_static_corner_logo_and_prefers_bottom_subtitle_band() {
        let mut samples = Vec::new();
        // Static TV logo in top-right across all 8 frames
        for m in 0..8 {
            samples.push(sample(m, 0.82, 0.04, 0.12, 0.08, 200));
        }
        // Real changing bottom subtitles across 6 frames
        for (idx, m) in [0, 1, 3, 4, 6, 7].into_iter().enumerate() {
            samples.push(sample(m, 0.18, 0.80, 0.64, 0.08, (idx as u8) * 35));
        }
        // One mid-frame background poster
        samples.push(sample(2, 0.40, 0.42, 0.18, 0.12, 120));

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
            // Left middle ("Hello"), right middle ("World"), bottom center ("16")
            samples.push(sample(m, 0.06, 0.40, 0.12, 0.09, 180));
            samples.push(sample(m, 0.62, 0.40, 0.13, 0.09, 180));
            samples.push(sample(m, 0.40, 0.79, 0.06, 0.09, 180));
        }
        let ranked = rank_bands(&samples, 3).expect("ranked");
        assert_eq!(ranked.len(), 3, "expected 3 separate bands, got {ranked:?}");
        for (_, band) in &ranked {
            let covers_left =
                band.bounds.x <= 78.0 / 640.0 && band.bounds.x + band.bounds.width >= 78.0 / 640.0;
            let covers_right = band.bounds.x <= 445.0 / 640.0
                && band.bounds.x + band.bounds.width >= 445.0 / 640.0;
            assert!(
                !(covers_left && covers_right),
                "collapsed separated middle pair: {:?}",
                band.bounds
            );
        }
    }
}
