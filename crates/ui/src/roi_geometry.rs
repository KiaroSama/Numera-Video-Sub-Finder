use nvsf_core::Rect;

const MIN_SIZE: f64 = 0.02;

pub(crate) fn rubber_band(a: (f64, f64), b: (f64, f64)) -> Option<Rect> {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (b.0 - a.0).abs(),
        (b.1 - a.1).abs(),
    )
    .ok()
}

pub(crate) fn draw(a: (f64, f64), b: (f64, f64)) -> Option<Rect> {
    rubber_band(a, b).filter(|rect| rect.width >= MIN_SIZE && rect.height >= MIN_SIZE)
}

pub(crate) fn transform(rect: Rect, delta: (f64, f64), edges: (i8, i8)) -> Option<Rect> {
    if edges == (0, 0) {
        return Rect::new(
            (rect.x + delta.0).clamp(0.0, (1.0 - rect.width).max(0.0)),
            (rect.y + delta.1).clamp(0.0, (1.0 - rect.height).max(0.0)),
            rect.width,
            rect.height,
        )
        .ok();
    }
    let resize = |lo: f64, hi: f64, shift: f64, edge: i8| match edge {
        -1 => ((lo + shift).clamp(0.0, (hi - MIN_SIZE).max(0.0)), hi),
        1 => (lo, (hi + shift).clamp((lo + MIN_SIZE).min(1.0), 1.0)),
        _ => (lo, hi),
    };
    let (left, right) = resize(rect.x, (rect.x + rect.width).min(1.0), delta.0, edges.0);
    let (top, bottom) = resize(rect.y, (rect.y + rect.height).min(1.0), delta.1, edges.1);
    Rect::new(left, top, right - left, bottom - top).ok()
}

/// Snaps a dragged/resized ROI rectangle magnetically to vertical and horizontal guides
/// (plus frame borders `0.0`, `0.5`, `1.0`). Returns `(snapped_rect, snapped_guide_id)`.
pub(crate) fn snap_rect_to_guides(
    rect: Rect,
    edges: (i8, i8),
    h_guides: &[(u64, f64)],
    v_guides: &[(u64, f64)],
    tol_x: f64,
    tol_y: f64,
) -> (Rect, Option<u64>) {
    let best_axis = |anchors: &[f64], targets: &[(Option<u64>, f64)], tol: f64| {
        let mut best: Option<(f64, f64, Option<u64>)> = None;
        for &anchor in anchors {
            for &(id, target) in targets {
                let d = (target - anchor).abs();
                if d <= tol && best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, target - anchor, id));
                }
            }
        }
        best
    };

    let mut v_targets: Vec<(Option<u64>, f64)> = Vec::with_capacity(v_guides.len() + 3);
    v_targets.push((None, 0.0));
    v_targets.push((None, 0.5));
    v_targets.push((None, 1.0));
    for &(id, pos) in v_guides {
        v_targets.push((Some(id), pos));
    }

    let mut h_targets: Vec<(Option<u64>, f64)> = Vec::with_capacity(h_guides.len() + 3);
    h_targets.push((None, 0.0));
    h_targets.push((None, 0.5));
    h_targets.push((None, 1.0));
    for &(id, pos) in h_guides {
        h_targets.push((Some(id), pos));
    }

    let mut out = rect;
    let mut active_id = None;
    let mut active_dist = f64::MAX;

    if edges == (0, 0) {
        if tol_x > 0.0
            && let Some((d, shift, gid)) = best_axis(
                &[rect.x, rect.x + rect.width / 2.0, rect.x + rect.width],
                &v_targets,
                tol_x,
            )
        {
            out.x = (rect.x + shift).clamp(0.0, (1.0 - rect.width).max(0.0));
            if let Some(id) = gid {
                active_id = Some(id);
                active_dist = d;
            }
        }
        if tol_y > 0.0
            && let Some((d, shift, gid)) = best_axis(
                &[rect.y, rect.y + rect.height / 2.0, rect.y + rect.height],
                &h_targets,
                tol_y,
            )
        {
            out.y = (rect.y + shift).clamp(0.0, (1.0 - rect.height).max(0.0));
            if let Some(id) = gid
                && d < active_dist
            {
                active_id = Some(id);
            }
        }
    } else {
        if edges.0 != 0 && tol_x > 0.0 {
            let edge_pos = if edges.0 < 0 {
                rect.x
            } else {
                rect.x + rect.width
            };
            if let Some((d, shift, gid)) = best_axis(&[edge_pos], &v_targets, tol_x) {
                let (left, right) = if edges.0 < 0 {
                    (
                        (rect.x + shift).clamp(0.0, (rect.x + rect.width - MIN_SIZE).max(0.0)),
                        rect.x + rect.width,
                    )
                } else {
                    (
                        rect.x,
                        (rect.x + rect.width + shift).clamp((rect.x + MIN_SIZE).min(1.0), 1.0),
                    )
                };
                out.x = left;
                out.width = right - left;
                if let Some(id) = gid {
                    active_id = Some(id);
                    active_dist = d;
                }
            }
        }
        if edges.1 != 0 && tol_y > 0.0 {
            let edge_pos = if edges.1 < 0 {
                rect.y
            } else {
                rect.y + rect.height
            };
            if let Some((d, shift, gid)) = best_axis(&[edge_pos], &h_targets, tol_y) {
                let (top, bottom) = if edges.1 < 0 {
                    (
                        (rect.y + shift).clamp(0.0, (rect.y + rect.height - MIN_SIZE).max(0.0)),
                        rect.y + rect.height,
                    )
                } else {
                    (
                        rect.y,
                        (rect.y + rect.height + shift).clamp((rect.y + MIN_SIZE).min(1.0), 1.0),
                    )
                };
                out.y = top;
                out.height = bottom - top;
                if let Some(id) = gid
                    && d < active_dist
                {
                    active_id = Some(id);
                }
            }
        }
    }
    (out.validate().unwrap_or(rect), active_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_drag_produces_top_left_and_positive_size() {
        let r = draw((0.75, 0.75), (0.25, 0.5)).unwrap();
        assert_eq!(r, Rect::new(0.25, 0.5, 0.5, 0.25).unwrap());
        assert!(rubber_band((0.25, 0.5), (0.26, 0.51)).is_some());
        assert!(draw((0.25, 0.5), (0.26, 0.51)).is_none());
    }

    #[test]
    fn moving_clamps_to_frame_without_changing_size() {
        let r = Rect::new(0.25, 0.25, 0.5, 0.5).unwrap();
        assert_eq!(
            transform(r, (1.0, -1.0), (0, 0)),
            Rect::new(0.5, 0.0, 0.5, 0.5).ok()
        );
    }

    #[test]
    fn resizing_stops_at_minimum_size_and_leaves_opposite_edges_fixed() {
        let r = Rect::new(0.25, 0.25, 0.5, 0.5).unwrap();
        let changed = transform(r, (1.0, 1.0), (-1, -1)).unwrap();
        assert!((changed.width - MIN_SIZE).abs() < 1e-9);
        assert!((changed.height - MIN_SIZE).abs() < 1e-9);
        assert_eq!(changed.x + changed.width, 0.75);
        assert_eq!(changed.y + changed.height, 0.75);
    }

    #[test]
    fn snap_rect_aligns_moves_and_resizes_to_guides_and_frame_center() {
        let r = Rect::new(0.21, 0.69, 0.4, 0.2).unwrap();
        let (snapped, gid) = snap_rect_to_guides(r, (0, 0), &[(7, 0.70)], &[(3, 0.20)], 0.02, 0.02);
        assert!((snapped.x - 0.20).abs() < 1e-9);
        assert!((snapped.y - 0.70).abs() < 1e-9);
        assert!(gid == Some(3) || gid == Some(7));

        let (resized, gid) = snap_rect_to_guides(r, (1, 0), &[], &[(9, 0.62)], 0.02, 0.02);
        assert!((resized.x + resized.width - 0.62).abs() < 1e-9);
        assert_eq!(gid, Some(9));

        // Out of tolerance stays untouched.
        let (untouched, gid) = snap_rect_to_guides(r, (0, 0), &[(1, 0.9)], &[(2, 0.9)], 0.01, 0.01);
        assert_eq!(untouched, r);
        assert_eq!(gid, None);
    }
}
