use crate::{Paths, Result, fail, inference::Ocr, media};
use nvsf_core::{ExtractConfig, Recognition, Rect};
use std::path::Path;

#[cfg(test)]
#[path = "region_tests.rs"]
mod tests;

#[cfg(test)]
struct Proposal {
    seed: Rect,
    bounds: Rect,
    moments: u8,
}

#[cfg(test)]
fn spatial_order(a: &Rect, b: &Rect) -> std::cmp::Ordering {
    a.y.total_cmp(&b.y)
        .then(a.x.total_cmp(&b.x))
        .then(a.width.total_cmp(&b.width))
        .then(a.height.total_cmp(&b.height))
}

#[cfg(test)]
fn overlap(a: Rect, b: Rect) -> f64 {
    let width = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    let height = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    width.max(0.0) * height.max(0.0) / (a.width * a.height).min(b.width * b.height)
}

/// Groups spatial proposals only; repetition is not evidence that text is dialogue.
#[cfg(test)]
fn proposals(moments: &[Vec<Rect>]) -> Result<Vec<Rect>> {
    if moments.is_empty() || moments.len() > 5 || moments.iter().any(|m| m.len() > 1000) {
        return Err(fail("Region proposal sample limit exceeded"));
    }
    let mut detections = Vec::new();
    for (moment, regions) in moments.iter().enumerate() {
        for &region in regions {
            detections.push((region.validate()?, moment));
        }
    }
    detections.sort_by(|a, b| spatial_order(&a.0, &b.0).then(a.1.cmp(&b.1)));
    let mut groups = Vec::<Proposal>::new();
    for (region, moment) in detections {
        // ponytail: fixed seeds prevent envelope-chain merging; at most 5000 boxes, O(n^2).
        let matching = groups
            .iter()
            .enumerate()
            .map(|(index, group)| (index, overlap(group.seed, region)))
            .filter(|(_, score)| *score >= 0.6)
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(index, _)| index);
        if let Some(index) = matching {
            let group = &mut groups[index];
            let left = group.bounds.x.min(region.x);
            let top = group.bounds.y.min(region.y);
            let right = (group.bounds.x + group.bounds.width).max(region.x + region.width);
            let bottom = (group.bounds.y + group.bounds.height).max(region.y + region.height);
            group.bounds = Rect::new(left, top, right - left, bottom - top)?;
            group.moments |= 1 << moment;
        } else {
            groups.push(Proposal {
                seed: region,
                bounds: region,
                moments: 1 << moment,
            });
        }
    }
    groups.sort_by(|a, b| {
        b.moments
            .count_ones()
            .cmp(&a.moments.count_ones())
            .then(spatial_order(&a.seed, &b.seed))
    });
    let mut result = groups
        .into_iter()
        .take(8)
        .map(|group| {
            let r = group.bounds;
            let left = (r.x - 0.01).max(0.0);
            let top = (r.y - 0.02).max(0.0);
            let right = (r.x + r.width + 0.01).min(1.0);
            let bottom = (r.y + r.height + 0.02).min(1.0);
            Rect::new(left, top, right - left, bottom - top)
        })
        .collect::<nvsf_core::Result<Vec<_>>>()?;
    if result.is_empty() {
        return Err(fail("No text region suggestions; select regions manually"));
    }
    result.sort_by(spatial_order);
    Ok(result)
}

pub use crate::region_suggest::SuggestReport;

pub fn suggest(paths: &Paths, input: &Path, language: &str) -> Result<Vec<Rect>> {
    crate::region_suggest::suggest_smart(paths, input, language, 0.0)
}

pub fn suggest_with_rotation(
    paths: &Paths,
    input: &Path,
    language: &str,
    rotation_deg: f64,
) -> Result<Vec<Rect>> {
    crate::region_suggest::suggest_smart(paths, input, language, rotation_deg)
}

pub fn suggest_detailed(
    paths: &Paths,
    input: &Path,
    language: &str,
    rotation_deg: f64,
) -> Result<SuggestReport> {
    crate::region_suggest::suggest_smart_detailed(paths, input, language, rotation_deg)
}

pub fn recognize_cue(
    paths: &Paths,
    input: &Path,
    at_ms: u64,
    region: Rect,
    language: &str,
) -> Result<Recognition> {
    recognize_cue_with_preprocessing(paths, input, at_ms, region, language, &[], false)
}

/// Resolve preprocessing at the requested source time, including edited cue intervals.
pub fn inversion_at(config: &ExtractConfig, at_ms: u64) -> Result<bool> {
    config.validate_timeline()?;
    if at_ms < config.start_ms || config.end_ms.is_some_and(|end| at_ms >= end) {
        return Err(fail("Cue preview time is outside the extraction range"));
    }
    if config.timeline.is_empty() {
        return Ok(false);
    }
    let segment = config
        .timeline_segment_at(at_ms)
        .and_then(|index| config.timeline.get(index))
        .filter(|segment| segment.enabled)
        .ok_or_else(|| fail("Cue preview time is excluded by the extraction timeline"))?;
    Ok(segment.invert)
}

pub fn recognize_cue_with_preprocessing(
    paths: &Paths,
    input: &Path,
    at_ms: u64,
    region: Rect,
    language: &str,
    exclusions: &[Rect],
    invert: bool,
) -> Result<Recognition> {
    recognize_cue_with_rotation(
        paths,
        input,
        at_ms,
        region,
        language,
        CuePreprocessing {
            exclusions,
            invert,
            rotation_deg: 0.0,
        },
    )
}

pub(crate) struct CuePreprocessing<'a> {
    pub exclusions: &'a [Rect],
    pub invert: bool,
    pub rotation_deg: f64,
}

fn recognition_crop(
    frame: &image::RgbImage,
    region: Rect,
    preprocessing: CuePreprocessing<'_>,
) -> Result<image::RgbImage> {
    let rotated = (preprocessing.rotation_deg.abs() > 0.05)
        .then(|| crate::preprocessing::rotate_image(frame, preprocessing.rotation_deg));
    crate::preprocessing::region_crop(
        rotated.as_ref().unwrap_or(frame),
        region,
        preprocessing.exclusions,
        preprocessing.invert,
    )
}

pub(crate) fn recognize_cue_with_rotation(
    paths: &Paths,
    input: &Path,
    at_ms: u64,
    region: Rect,
    language: &str,
    preprocessing: CuePreprocessing<'_>,
) -> Result<Recognition> {
    if !preprocessing.rotation_deg.is_finite()
        || !(-180.0..=180.0).contains(&preprocessing.rotation_deg)
    {
        return Err(fail("Rotation angle must be between -180 and 180 degrees"));
    }
    region.validate()?;
    let exclusions = preprocessing.exclusions;
    if exclusions.len() > 32 {
        return Err(fail("Cue recognition allows at most 32 exclusion regions"));
    }
    for exclusion in exclusions {
        exclusion.validate()?;
    }
    let frame = media::MediaRuntime::load(paths)?.preview(input, at_ms)?;
    let crop = recognition_crop(&frame, region, preprocessing)?;
    let mut ocr = Ocr::new(paths, language, "auto", 2, false)?;
    let boxes = ocr.detect(&crop)?;
    let mut text = Vec::new();
    let mut confidence = 0.0;
    for (x, y, w, h) in boxes {
        let r = ocr.recognize(&image::imageops::crop_imm(&crop, x, y, w, h).to_image())?;
        if !r.text.trim().is_empty() {
            text.push(r.text);
            confidence += r.confidence.unwrap_or(0.0);
        }
    }
    if text.is_empty() {
        return Err(fail("Cue crop is unreadable; existing user text preserved"));
    }
    Ok(Recognition {
        confidence: Some(confidence / text.len() as f32),
        text: text.join("\n"),
        crop: None,
    })
}
