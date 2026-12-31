//! GPU-accelerated spatiotemporal multi-region subtitle suggestion.
//!
//! Opens ONE persistent hardware-accelerated `MediaSession` (scaled to
//! `MAX_DETECT_WIDTH = 720` directly in the native decoder), runs ONNX text
//! detection on the GPU provider (`DirectML`/`CUDA`, automatic CPU fallback),
//! clusters bottom/top/left/right bands while rejecting static watermarks,
//! verifies candidates with batched GPU OCR, and segments active subtitle
//! time intervals so silent stretches receive no region box.

use crate::region_suggest_bands::{Band, DetectionSample, rank_bands, select_final_regions};
use crate::region_suggest_timeline::{bounds_of_rects, segment_bands};
use crate::{Paths, Result, fail, inference::Ocr, media};
use image::{RgbImage, imageops};
use nvsf_core::Rect;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

const SHORT_WITNESS_MS: u64 = 2_500;
const SHORT_CLIP_MS: u64 = 30_000;
const MAX_DETECT_WIDTH: u32 = 720;
const SIG_GRID: u32 = 8;
const SHORT_SAMPLES: usize = 16;
const LONG_SAMPLES: usize = 48;
const DETECT_BUDGET: Duration = Duration::from_secs(36);
const TOTAL_BUDGET: Duration = Duration::from_secs(48);

/// Diagnostic report returned by `suggest_smart_detailed`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SuggestReport {
    pub regions: Vec<Rect>,
    pub provider: String,
    pub decode_backend: String,
    pub sampled_frames: usize,
    pub elapsed_ms: u64,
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

fn is_readable_subtitle_text(text: &str) -> bool {
    let letters: usize = text.chars().filter(|c| c.is_alphanumeric()).count();
    letters >= 2
}

fn sample_timestamps(duration_ms: u64) -> Vec<u64> {
    let count = if duration_ms <= SHORT_CLIP_MS {
        SHORT_SAMPLES
    } else {
        LONG_SAMPLES
    };
    let mut ordered = BTreeSet::new();
    let span = duration_ms.saturating_mul(94) / 100;
    let start = duration_ms.saturating_mul(3) / 100;
    for i in 0..count {
        let frac = if count <= 1 {
            0
        } else {
            (i as u64).saturating_mul(span) / (count as u64 - 1)
        };
        let t = start
            .saturating_add(frac)
            .min(duration_ms.saturating_sub(1));
        ordered.insert(t);
    }
    let linear: Vec<u64> = ordered.into_iter().collect();
    // Interleave via bisection so early budget cutoff still samples 0%..100% evenly.
    let mut out = Vec::with_capacity(linear.len());
    let mut queue = std::collections::VecDeque::from([(0usize, linear.len())]);
    while let Some((lo, hi)) = queue.pop_front() {
        if lo >= hi {
            continue;
        }
        let mid = lo + (hi - lo) / 2;
        out.push(linear[mid]);
        if mid > lo {
            queue.push_back((lo, mid));
        }
        if mid + 1 < hi {
            queue.push_back((mid + 1, hi));
        }
    }
    out
}

fn verify_band_ocr_batch(
    ocr: &mut Ocr,
    frames: &[RgbImage],
    band: &Band,
    deadline_started: Instant,
) -> Option<f32> {
    if deadline_started.elapsed() >= TOTAL_BUDGET {
        return None;
    }
    let mut crops = Vec::new();
    for &(m_idx, sample_rect) in &band.verify_samples {
        let Some(frame) = frames.get(m_idx) else {
            continue;
        };
        if let Ok(crop) = crate::preprocessing::region_crop(frame, sample_rect, &[], false) {
            crops.push(crop);
        }
    }
    if crops.is_empty() {
        return None;
    }
    let recs = ocr.recognize_batch(&crops).ok()?;
    let mut best: Option<f32> = None;
    for rec in recs {
        let conf = rec.confidence.unwrap_or(0.0);
        if conf >= 0.45 && is_readable_subtitle_text(&rec.text) {
            best = Some(best.map_or(conf, |prev| prev.max(conf)));
        }
    }
    best
}

pub fn suggest_smart(
    paths: &Paths,
    input: &Path,
    language: &str,
    rotation_deg: f64,
) -> Result<Vec<Rect>> {
    suggest_smart_detailed(paths, input, language, rotation_deg).map(|r| r.regions)
}

pub fn suggest_smart_detailed(
    paths: &Paths,
    input: &Path,
    language: &str,
    rotation_deg: f64,
) -> Result<SuggestReport> {
    let started = Instant::now();
    let runtime = media::MediaRuntime::load(paths)?;
    let info = runtime.probe(input)?;
    let duration = info.duration_ms.unwrap_or(10_000);
    let is_short_witness = duration <= SHORT_WITNESS_MS;

    let mut ocr = Ocr::new(paths, language, "auto", 2, false)?;
    let ocr_provider = ocr.provider.clone();
    let mut session = media::MediaSession::open(&runtime, input)?;
    let targets = sample_timestamps(duration);

    let mut collected: Vec<(u64, RgbImage, Vec<DetectionSample>)> =
        Vec::with_capacity(targets.len());
    let mut decode_backend = String::from("unknown");
    let mut use_keyframe_step = true;

    for at in targets {
        if collected.len() >= 6 && started.elapsed() >= DETECT_BUDGET {
            break;
        }
        let decoded = if use_keyframe_step {
            match session.frame(at, 3, MAX_DETECT_WIDTH) {
                Ok(frame) => frame,
                Err(_) => {
                    // Older bundled DLLs only accept steps -1..=2; fall back cleanly.
                    use_keyframe_step = false;
                    let Ok(frame) = session.frame(at, 0, MAX_DETECT_WIDTH) else {
                        continue;
                    };
                    frame
                }
            }
        } else {
            let Ok(frame) = session.frame(at, 0, MAX_DETECT_WIDTH) else {
                continue;
            };
            frame
        };
        if decode_backend == "unknown"
            && let Ok(Some(status)) = session.decode_status()
            && let Some(backend) = status.backend
        {
            decode_backend = format!("{backend:?}").to_ascii_lowercase();
        }
        let frame = if rotation_deg.abs() > 0.05 {
            crate::preprocessing::rotate_image(&decoded.image, rotation_deg)
        } else {
            decoded.image
        };
        let boxes = ocr.detect(&frame)?;
        let dw = f64::from(frame.width().max(1));
        let dh = f64::from(frame.height().max(1));
        let mut frame_samples = Vec::with_capacity(boxes.len());
        for (x, y, w, h) in boxes {
            if let Ok(rect) = Rect::new(
                f64::from(x) / dw,
                f64::from(y) / dh,
                f64::from(w) / dw,
                f64::from(h) / dh,
            ) {
                let sig = luma_sig_8x8(&frame, rect);
                frame_samples.push(DetectionSample {
                    moment: 0,
                    rect,
                    sig,
                });
            }
        }
        collected.push((decoded.time_ms, frame, frame_samples));
    }
    drop(session);

    // Sort chronologically so moment indices match real video timeline order.
    collected.sort_by_key(|(t, _, _)| *t);
    let mut frames: Vec<RgbImage> = Vec::with_capacity(collected.len());
    let mut sample_times_ms: Vec<u64> = Vec::with_capacity(collected.len());
    let mut samples: Vec<DetectionSample> = Vec::new();
    for (moment, (time_ms, frame, frame_samples)) in collected.into_iter().enumerate() {
        sample_times_ms.push(time_ms);
        frames.push(frame);
        for mut s in frame_samples {
            s.moment = moment;
            samples.push(s);
        }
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

    let mut verified = Vec::new();
    for (score, band) in ranked.iter().take(6) {
        if started.elapsed() >= TOTAL_BUDGET {
            break;
        }
        if let Some(conf) = verify_band_ocr_batch(&mut ocr, &frames, band, started) {
            verified.push((*score * (0.7 + 0.3 * f64::from(conf)), band));
        }
    }
    verified.sort_by(|a, b| b.0.total_cmp(&a.0));

    let chosen: Vec<(f64, &Band)> = if !verified.is_empty() {
        verified
    } else {
        ranked.iter().map(|(s, b)| (*s, b)).collect()
    };

    let selected_rects = select_final_regions(chosen.clone(), frames.len(), is_short_witness)?;
    // Pair each selected spatial box with its matching band so we can emit timed intervals.
    let mut paired: Vec<(f64, &Band, Rect)> = Vec::new();
    for rect in selected_rects {
        let best_band = chosen
            .iter()
            .filter_map(|&(score, band)| {
                let b = bounds_of_rects(&band.rects, band.vertical).unwrap_or(band.bounds);
                let iou_y = (b.y + b.height).min(rect.y + rect.height) - b.y.max(rect.y);
                if iou_y > 0.0 {
                    Some((iou_y, score, band))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, score, band)) = best_band {
            paired.push((score, band, rect));
        }
    }
    let regions = if paired.is_empty() {
        select_final_regions(chosen, frames.len(), is_short_witness)?
    } else {
        segment_bands(&paired, &sample_times_ms, duration, is_short_witness)?
    };

    let elapsed_ms = started.elapsed().as_millis() as u64;
    let log = crate::logging::Log::new(paths, "nvsf-suggest");
    log.event(
        "INFO",
        "SUGGEST",
        &format!(
            "provider={ocr_provider} decode_backend={decode_backend} sampled={} regions={} elapsed_ms={elapsed_ms}",
            frames.len(),
            regions.len()
        ),
    );
    Ok(SuggestReport {
        regions,
        provider: ocr_provider,
        decode_backend,
        sampled_frames: frames.len(),
        elapsed_ms,
    })
}
