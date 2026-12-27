use crate::{Result, fail};
use image::{RgbImage, imageops};
use ndarray::Array4;
use nvsf_core::Rect;

#[cfg(test)]
#[path = "preprocessing_tests.rs"]
mod tests;

/// Rotate a decoded frame around its center so vertical or tilted subtitles become horizontal.
/// Preserves exact fast lossless paths for 0°, 90°, 180°, and 270° rotations.
pub(crate) fn rotate_image(image: &RgbImage, angle_deg: f64) -> RgbImage {
    let norm = angle_deg.rem_euclid(360.0);
    if norm < 0.05 || (360.0 - norm) < 0.05 {
        return image.clone();
    }
    if (norm - 90.0).abs() < 0.05 {
        return imageops::rotate90(image);
    }
    if (norm - 180.0).abs() < 0.05 {
        return imageops::rotate180(image);
    }
    if (norm - 270.0).abs() < 0.05 {
        return imageops::rotate270(image);
    }
    let (sw, sh) = (image.width(), image.height());
    let rad = angle_deg.to_radians();
    let cos = rad.cos();
    let sin = rad.sin();
    let out_w = ((f64::from(sw) * cos.abs() + f64::from(sh) * sin.abs()).ceil() as u32).max(1);
    let out_h = ((f64::from(sw) * sin.abs() + f64::from(sh) * cos.abs()).ceil() as u32).max(1);
    let cx_src = (f64::from(sw) - 1.0) * 0.5;
    let cy_src = (f64::from(sh) - 1.0) * 0.5;
    let cx_dst = (f64::from(out_w) - 1.0) * 0.5;
    let cy_dst = (f64::from(out_h) - 1.0) * 0.5;
    let src_raw = image.as_raw();
    let src_stride = sw as usize * 3;
    let mut dst = RgbImage::new(out_w, out_h);
    let dst_raw = dst.as_mut();
    let max_x = f64::from(sw - 1);
    let max_y = f64::from(sh - 1);
    for dy in 0..out_h {
        let oy = f64::from(dy) - cy_dst;
        let dst_row = dy as usize * out_w as usize * 3;
        for dx in 0..out_w {
            let ox = f64::from(dx) - cx_dst;
            let sx = ox * cos + oy * sin + cx_src;
            let sy = -ox * sin + oy * cos + cy_src;
            if sx < 0.0 || sy < 0.0 || sx > max_x || sy > max_y {
                continue;
            }
            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(sw as usize - 1);
            let y1 = (y0 + 1).min(sh as usize - 1);
            let fx = (sx - x0 as f64) as f32;
            let fy = (sy - y0 as f64) as f32;
            let w00 = (1.0 - fx) * (1.0 - fy);
            let w10 = fx * (1.0 - fy);
            let w01 = (1.0 - fx) * fy;
            let w11 = fx * fy;
            let i00 = y0 * src_stride + x0 * 3;
            let i10 = y0 * src_stride + x1 * 3;
            let i01 = y1 * src_stride + x0 * 3;
            let i11 = y1 * src_stride + x1 * 3;
            let di = dst_row + dx as usize * 3;
            for c in 0..3 {
                let v = f32::from(src_raw[i00 + c]) * w00
                    + f32::from(src_raw[i10 + c]) * w10
                    + f32::from(src_raw[i01 + c]) * w01
                    + f32::from(src_raw[i11 + c]) * w11;
                dst_raw[di + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    dst
}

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
