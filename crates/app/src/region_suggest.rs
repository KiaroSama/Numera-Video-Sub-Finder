//! High-accuracy multi-frame subtitle region suggestion.
//!
//! Samples up to 16 stratified frames across 5%..95% of the video, runs the
//! detector on downscaled frames (`MAX_DETECT_WIDTH = 720`), delegates band
//! clustering, per-moment coverage-histogram bounds, multi-line merging, and
//! watermark suppression to `region_suggest_bands`, and verifies the top
//! candidates with lightweight OCR using subtitle-shaped crops.

use crate::region_suggest_bands::{Band, DetectionSample, rank_bands, select_final_regions};
use crate::{Paths, Result, fail, inference::Ocr, media};
use image::{RgbImage, imageops};
use nvsf_core::Rect;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

const SAMPLE_FRACTIONS: [u64; 16] = [
    5, 11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 71, 77, 83, 89, 95,
];
const SIG_GRID: u32 = 8;
const SHORT_WITNESS_MS: u64 = 2_500;
const MAX_DETECT_WIDTH: u32 = 720;
const DETECT_BUDGET: Duration = Duration::from_secs(34);
const TOTAL_BUDGET: Duration = Duration::from_secs(44);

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

fn is_readable_subtitle_text(text: &str) -> bool {
    let letters: usize = text.chars().filter(|c| c.is_alphanumeric()).count();
    letters >= 2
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

fn verify_band_ocr(
    ocr: &mut Ocr,
    frames: &[RgbImage],
    band: &Band,
    deadline_started: Instant,
) -> Option<f32> {
    for &(m_idx, sample_rect) in &band.verify_samples {
        if deadline_started.elapsed() >= TOTAL_BUDGET {
            break;
        }
        let Some(frame) = frames.get(m_idx) else {
            continue;
        };
        let Ok(crop) = crate::preprocessing::region_crop(frame, sample_rect, &[], false) else {
            continue;
        };
        if let Ok(rec) = ocr.recognize(&crop) {
            let conf = rec.confidence.unwrap_or(0.0);
            if conf >= 0.45 && is_readable_subtitle_text(&rec.text) {
                return Some(conf);
            }
        }
    }
    None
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
    let mut sampled_times = BTreeSet::new();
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

    // Verify top candidates with lightweight OCR using up to two subtitle-shaped crops per band.
    let mut verified = Vec::new();
    for (score, band) in ranked.iter().take(4) {
        if started.elapsed() >= TOTAL_BUDGET {
            break;
        }
        if let Some(conf) = verify_band_ocr(&mut ocr, &frames, band, started) {
            verified.push((*score * (0.7 + 0.3 * f64::from(conf)), band));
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
