use crate::{Result, fail};
use image::{RgbImage, imageops};
use ndarray::Array4;
use nvsf_core::Rect;

#[cfg(test)]
#[path = "preprocessing_tests.rs"]
mod tests;

/// Builds recognition pixels while preserving source pixels and keeping masks black.
pub(crate) fn region_crop(
    image: &RgbImage,
    region: Rect,
    exclusions: &[Rect],
    invert: bool,
) -> Result<RgbImage> {
    let (x, y, width, height) = region.pixels(image.width(), image.height())?;
    let mut crop = imageops::crop_imm(image, x, y, width, height).to_image();
    if invert {
        imageops::invert(&mut crop);
    }
    let stride = width as usize * 3;
    let raw = crop.as_mut();
    for exclusion in exclusions {
        let (ex, ey, ew, eh) = exclusion.pixels(image.width(), image.height())?;
        let x0 = ex.max(x).saturating_sub(x) as usize;
        let x1 = (ex + ew).min(x + width).saturating_sub(x) as usize;
        let y0 = ey.max(y).saturating_sub(y) as usize;
        let y1 = (ey + eh).min(y + height).saturating_sub(y) as usize;
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let b0 = x0 * 3;
        let b1 = x1 * 3;
        for py in y0..y1 {
            let row = py * stride;
            raw[row + b0..row + b1].fill(0);
        }
    }
    Ok(crop)
}

fn validate(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 33_177_600 {
        return Err(fail("Invalid or oversized OCR image dimensions"));
    }
    Ok(())
}

fn detector_size(width: u32, height: u32) -> Result<(u32, u32)> {
    validate(width, height)?;
    // Keep the qualified detector scale until its DB/crop consumer can change with it.
    let ratio = 960.0 / width.max(height) as f32;
    let aligned = |side: u32| ((side as f32 * ratio / 32.0).round().max(1.0) as u32) * 32;
    Ok((aligned(width), aligned(height)))
}

fn recognition_size(width: u32, height: u32) -> Result<(u32, u32)> {
    validate(width, height)?;
    let scaled = 48.0 * f64::from(width) / f64::from(height);
    let padded = scaled.max(320.0).floor().min(3200.0) as u32;
    Ok(((scaled.ceil() as u32).min(padded), padded))
}

pub(crate) fn detected_regions(
    output: ndarray::ArrayViewD<'_, f32>,
    width: usize,
    height: usize,
    source_w: u32,
    source_h: u32,
) -> Result<Vec<(u32, u32, u32, u32)>> {
    validate(source_w, source_h)?;
    let boxes = crate::vision::db_regions(output, width, height, source_w, source_h)?;
    Ok(boxes
        .into_iter()
        .filter_map(|(x, y, w, h)| {
            let w = w.min(source_w.saturating_sub(x));
            let h = h.min(source_h.saturating_sub(y));
            (w > 0 && h > 0).then_some((x, y, w, h))
        })
        .collect())
}

fn make_norm_lut(mean: f32, std: f32) -> [f32; 256] {
    let mut lut = [0.0f32; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        *slot = (i as f32 / 255.0 - mean) / std;
    }
    lut
}

fn detector_luts() -> &'static [[f32; 256]; 3] {
    static LUTS: std::sync::OnceLock<[[f32; 256]; 3]> = std::sync::OnceLock::new();
    LUTS.get_or_init(|| {
        [
            make_norm_lut(0.485, 0.229),
            make_norm_lut(0.456, 0.224),
            make_norm_lut(0.406, 0.225),
        ]
    })
}

fn recognition_lut() -> &'static [f32; 256] {
    static LUT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| make_norm_lut(0.5, 0.5))
}

pub(crate) fn detector(image: &RgbImage) -> Result<Array4<f32>> {
    let (width, height) = detector_size(image.width(), image.height())?;
    let resized = imageops::resize(image, width, height, imageops::FilterType::Triangle);
    let w = width as usize;
    let h = height as usize;
    let plane = w * h;
    let mut input = Array4::<f32>::zeros((1, 3, h, w));
    let [lut0, lut1, lut2] = detector_luts();
    if let Some(slice) = input.as_slice_mut() {
        let (ch0, rest) = slice.split_at_mut(plane);
        let (ch1, ch2) = rest.split_at_mut(plane);
        for (i, rgb) in resized.as_raw().as_chunks::<3>().0.iter().enumerate() {
            ch0[i] = lut0[usize::from(rgb[2])];
            ch1[i] = lut1[usize::from(rgb[1])];
            ch2[i] = lut2[usize::from(rgb[0])];
        }
    }
    Ok(input)
}

pub(crate) fn recognition(crop: &RgbImage) -> Result<Array4<f32>> {
    let (width, padded) = recognition_size(crop.width(), crop.height())?;
    // Linear filter family; byte parity with OpenCV INTER_LINEAR remains separately qualified.
    let resized = imageops::resize(crop, width, 48, imageops::FilterType::Triangle);
    let w = width as usize;
    let pad = padded as usize;
    let plane = 48 * pad;
    let mut input = Array4::<f32>::zeros((1, 3, 48, pad));
    let lut = recognition_lut();
    if let Some(slice) = input.as_slice_mut() {
        let (ch0, rest) = slice.split_at_mut(plane);
        let (ch1, ch2) = rest.split_at_mut(plane);
        let raw = resized.as_raw();
        let src_stride = w * 3;
        for y in 0..48 {
            let dst_row = y * pad;
            let src_row = &raw[y * src_stride..(y + 1) * src_stride];
            for (x, rgb) in src_row.as_chunks::<3>().0.iter().enumerate() {
                let idx = dst_row + x;
                ch0[idx] = lut[usize::from(rgb[2])];
                ch1[idx] = lut[usize::from(rgb[1])];
                ch2[idx] = lut[usize::from(rgb[0])];
            }
        }
    }
    Ok(input)
}
