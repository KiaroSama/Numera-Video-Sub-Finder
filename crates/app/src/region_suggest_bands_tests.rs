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
        let covers_right = region.x <= 445.0 / 640.0 && region.x + region.width >= 445.0 / 640.0;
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
    assert_eq!(coverage_bounds(&v, fb, true).unwrap(), fb);
    let mut s = Vec::new();
    for (i, m) in (0..6).enumerate() {
        s.push(sample(m, 0.20, 0.78, 0.60, 0.045, (i as u8) * 35));
        s.push(sample(m, 0.22, 0.86, 0.56, 0.045, (i as u8) * 40 + 10));
    }
    let merged = rank_bands(&s, 6).unwrap();
    assert_eq!(merged.len(), 1);
    assert!(merged[0].1.bounds.height <= MAX_BAND_HEIGHT);
}

#[test]
fn selected_vertical_columns_keep_their_own_timeline() {
    let make_band = |x, moments: [usize; 3]| {
        let bounds = Rect::new(x, 0.42, 0.10, 0.36).expect("bounds");
        Band {
            bounds,
            vertical: true,
            moments: moments.into_iter().collect(),
            sigs: Vec::new(),
            rects: vec![bounds],
            items: Vec::new(),
            verify_samples: Vec::new(),
        }
    };
    let left = make_band(0.05, [1, 2, 3]);
    let right = make_band(0.85, [5, 6, 7]);
    let selected =
        select_final_bands(vec![(1.0, &left), (0.9, &right)], 8, false).expect("selected");
    assert_eq!(selected.len(), 2);
    assert!(std::ptr::eq(selected[0].1, &left));
    assert!(std::ptr::eq(selected[1].1, &right));
    assert_eq!(selected[0].2, pad_band(left.bounds, true).unwrap());
    assert_eq!(selected[1].2, pad_band(right.bounds, true).unwrap());

    let timed = crate::region_suggest_timeline::segment_bands(
        &selected,
        &[0, 10000, 20000, 30000, 40000, 50000, 60000, 70000],
        80000,
        false,
    )
    .expect("timed");
    assert_eq!(timed.len(), 2);
    assert_eq!(
        timed[0],
        selected[0].2.with_window(Some(5000), Some(35000)).unwrap()
    );
    assert_eq!(
        timed[1],
        selected[1].2.with_window(Some(45000), Some(70250)).unwrap()
    );
}
