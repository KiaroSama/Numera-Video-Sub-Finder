use crate::{Result, fail};
use image::RgbImage;
use ndarray::ArrayViewD;

pub fn db_regions(
    output: ArrayViewD<'_, f32>,
    width: usize,
    height: usize,
    source_w: u32,
    source_h: u32,
) -> Result<Vec<(u32, u32, u32, u32)>> {
    if output.shape() != [1, 1, height, width]
        || output.iter().any(|v| !v.is_finite())
        || source_w == 0
        || source_h == 0
        || width == 0
        || height == 0
        || width.checked_mul(height).is_none_or(|n| n > 4_000_000)
    {
        return Err(fail("Detector output exceeds limit"));
    }
    let plane = output.as_slice();
    let at = |x: usize, y: usize| -> f32 {
        match plane {
            Some(slice) => slice[y * width + x],
            None => output[[0, 0, y, x]],
        }
    };
    let mut seen = vec![false; width * height];
    let mut stack = Vec::new();
    let mut boxes = Vec::new();
    for y in 0..height {
        let row_offset = y * width;
        for x in 0..width {
            let index = row_offset + x;
            if seen[index] || at(x, y) < 0.3 {
                continue;
            }
            stack.clear();
            stack.push((x, y));
            seen[index] = true;
            let (mut left, mut top, mut right, mut bottom) = (x, y, x, y);
            let mut sum = 0.0f32;
            let mut count = 0usize;
            while let Some((cx, cy)) = stack.pop() {
                left = left.min(cx);
                top = top.min(cy);
                right = right.max(cx);
                bottom = bottom.max(cy);
                sum += at(cx, cy);
                count += 1;
                if cx > 0 {
                    let i = cy * width + (cx - 1);
                    if !seen[i] && at(cx - 1, cy) >= 0.3 {
                        seen[i] = true;
                        stack.push((cx - 1, cy));
                    }
                }
                if cx + 1 < width {
                    let i = cy * width + (cx + 1);
                    if !seen[i] && at(cx + 1, cy) >= 0.3 {
                        seen[i] = true;
                        stack.push((cx + 1, cy));
                    }
                }
                if cy > 0 {
                    let i = (cy - 1) * width + cx;
                    if !seen[i] && at(cx, cy - 1) >= 0.3 {
                        seen[i] = true;
                        stack.push((cx, cy - 1));
                    }
                }
                if cy + 1 < height {
                    let i = (cy + 1) * width + cx;
                    if !seen[i] && at(cx, cy + 1) >= 0.3 {
                        seen[i] = true;
                        stack.push((cx, cy + 1));
                    }
                }
            }
            if count < 4 || sum / (count as f32) < 0.6 {
                continue;
            }
            // ponytail: axis-aligned DB components; polygon expansion needed for strongly rotated lines.
            let pad = ((bottom - top + 1) as f64 * 0.35).ceil() as usize;
            left = left.saturating_sub(pad);
            top = top.saturating_sub(pad);
            right = (right + pad + 1).min(width);
            bottom = (bottom + pad + 1).min(height);
            let sx = (left as u64 * u64::from(source_w) / width as u64) as u32;
            let sy = (top as u64 * u64::from(source_h) / height as u64) as u32;
            let ex = (right as u64 * u64::from(source_w) / width as u64) as u32;
            let ey = (bottom as u64 * u64::from(source_h) / height as u64) as u32;
            if ex > sx && ey > sy {
                boxes.push((sx, sy, ex - sx, ey - sy));
            }
            if boxes.len() >= 1000 {
                return Err(fail("Too many detected text regions"));
            }
        }
    }
    boxes.sort_by_key(|b| (b.1, b.0));
    Ok(boxes)
}

/// Computes a compact luminance + edge-gradient + high-contrast text-mask signature.
///
/// Raw RGB averages change whenever moving video backgrounds shift behind static
/// subtitles, triggering redundant OCR on almost every frame. Weighting horizontal
/// and vertical edge energy plus bright/high-contrast pixels stabilizes static text
/// while still reacting quickly when subtitle glyphs appear, disappear, or change.
pub fn signature(image: &RgbImage) -> Vec<u8> {
    const DST_W: usize = 64;
    const DST_H: usize = 16;
    let src_w = image.width() as usize;
    let src_h = image.height() as usize;
    let mut out = vec![0u8; DST_W * DST_H * 3];
    if src_w == 0 || src_h == 0 {
        return out;
    }
    let raw = image.as_raw();
    let stride = src_w * 3;
    let mut luma = [0u8; DST_W * DST_H];
    let mut bright = [0u8; DST_W * DST_H];
    for dy in 0..DST_H {
        let y0 = dy * src_h / DST_H;
        let y1 = ((dy + 1) * src_h / DST_H).max(y0 + 1).min(src_h);
        for dx in 0..DST_W {
            let x0 = dx * src_w / DST_W;
            let x1 = ((dx + 1) * src_w / DST_W).max(x0 + 1).min(src_w);
            let mut sum_luma = 0u64;
            let mut sum_edge = 0u64;
            let mut bright_count = 0u64;
            let mut count = 0u64;
            let mut prev_luma = 0u8;
            for sy in y0..y1 {
                let row = sy * stride;
                let mut first = true;
                for sx in x0..x1 {
                    let i = row + sx * 3;
                    // Fast integer BT.601 luma approximation.
                    let l = ((u32::from(raw[i]) * 77
                        + u32::from(raw[i + 1]) * 150
                        + u32::from(raw[i + 2]) * 29)
                        >> 8) as u8;
                    sum_luma += u64::from(l);
                    if !first {
                        let diff = l.abs_diff(prev_luma);
                        if diff >= 32 {
                            sum_edge += u64::from(diff);
                        }
                    }
                    prev_luma = l;
                    first = false;
                    if l >= 195 {
                        bright_count += 1;
                    }
                    count += 1;
                }
            }
            let idx = dy * DST_W + dx;
            luma[idx] = (sum_luma / count) as u8;
            let edge = (sum_edge / count).min(255) as u8;
            bright[idx] = ((bright_count * 255) / count).min(255) as u8;
            let dst = idx * 3;
            out[dst] = edge;
            out[dst + 1] = bright[idx];
            // Quantize cell luma coarsely so subtle lighting drift stays silent.
            out[dst + 2] = luma[idx] & 0xF0;
        }
    }
    out
}

pub fn changed(a: &[u8], b: &[u8], threshold: f32) -> bool {
    if a.len() != b.len() || a.is_empty() {
        return true;
    }
    let cells = a.len() / 3;
    if cells == 0 {
        return true;
    }
    let mut edge_diff = 0u64;
    let mut bright_diff = 0u64;
    let mut luma_diff = 0u64;
    let mut strong_cells = 0usize;
    for i in 0..cells {
        let base = i * 3;
        let de = u64::from(a[base].abs_diff(b[base]));
        let db = u64::from(a[base + 1].abs_diff(b[base + 1]));
        let dl = u64::from(a[base + 2].abs_diff(b[base + 2]));
        edge_diff += de;
        bright_diff += db;
        luma_diff += dl;
        if de >= 18 || db >= 40 {
            strong_cells += 1;
        }
    }
    // Weight text-edge and high-contrast mask changes heavily over background luma.
    let score = (edge_diff as f32 * 0.50 + bright_diff as f32 * 0.40 + luma_diff as f32 * 0.10)
        / (cells as f32);
    score > threshold || (strong_cells >= 4 && threshold >= 1.5)
}
