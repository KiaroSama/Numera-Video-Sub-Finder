use super::*;

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}

fn contains(outer: Rect, inner: Rect) -> bool {
    outer.x <= inner.x
        && outer.y <= inner.y
        && outer.x + outer.width >= inner.x + inner.width
        && outer.y + outer.height >= inner.y + inner.height
}

#[test]
fn full_frame_proposals_preserve_middle_and_disconnected_regions() {
    let locations = vec![
        rect(0.1, 0.08, 0.3, 0.05),
        rect(0.1, 0.45, 0.2, 0.06),
        rect(0.65, 0.45, 0.2, 0.06),
        rect(0.4, 0.85, 0.4, 0.05),
        rect(0.92, 0.3, 0.04, 0.3),
    ];
    let result = proposals(&[locations.clone(), locations.clone()]).unwrap();
    assert_eq!(result.len(), 5);
    for location in locations {
        assert_eq!(result.iter().filter(|&&r| contains(r, location)).count(), 1);
    }
}

#[test]
fn repeated_jitter_is_one_proposal_with_all_observed_bounds() {
    let a = rect(0.2, 0.45, 0.3, 0.05);
    let b = rect(0.21, 0.455, 0.3, 0.05);
    let result = proposals(&[vec![a, a], vec![b]]).unwrap();
    assert_eq!(result.len(), 1);
    assert!(contains(result[0], a));
    assert!(contains(result[0], b));
}

#[test]
fn proposals_are_order_independent_and_fixed_seeds_do_not_bridge_regions() {
    let a = rect(0.1, 0.45, 0.2, 0.06);
    let b = rect(0.16, 0.45, 0.2, 0.06);
    let c = rect(0.24, 0.45, 0.2, 0.06);
    let moments = vec![vec![a, b, c], vec![a, b, c]];
    let result = proposals(&moments).unwrap();
    assert_eq!(result.len(), 2);
    let reversed = moments
        .into_iter()
        .rev()
        .map(|mut m| {
            m.reverse();
            m
        })
        .collect::<Vec<_>>();
    assert_eq!(proposals(&reversed).unwrap(), result);
}

#[test]
fn repeated_moments_rank_above_single_frame_duplicates_at_eight_region_limit() {
    let transient = (0..8).map(|i| rect(i as f64 * 0.12, 0.1, 0.06, 0.04));
    let repeated = rect(0.4, 0.8, 0.2, 0.05);
    let mut first = transient.collect::<Vec<_>>();
    first.extend(std::iter::repeat_n(first[0], 30));
    first.push(repeated);
    let result = proposals(&[first, vec![repeated]]).unwrap();
    assert_eq!(result.len(), 8);
    assert!(result.iter().any(|&r| contains(r, repeated)));
    assert!(
        !result
            .iter()
            .any(|&r| contains(r, rect(0.84, 0.1, 0.06, 0.04)))
    );
}

#[test]
fn proposals_clip_padding_and_fail_without_inventing_bottom_regions() {
    let result = proposals(&[vec![rect(0.0, 0.0, 0.1, 0.05), rect(0.9, 0.95, 0.1, 0.05)]]).unwrap();
    assert_eq!(result.len(), 2);
    for &r in &result {
        r.validate().unwrap();
    }
    assert_eq!((result[0].x, result[0].y), (0.0, 0.0));
    assert_eq!(result[1].x + result[1].width, 1.0);
    assert_eq!(result[1].y + result[1].height, 1.0);
    for empty in [vec![], vec![vec![]], vec![vec![], vec![]]] {
        assert!(proposals(&empty).is_err());
    }
    assert!(proposals(&vec![vec![]; 6]).is_err());
    assert!(proposals(&[vec![Rect::default(); 1001]]).is_err());
    let invalid = Rect {
        x: f64::NAN,
        ..Rect::default()
    };
    assert!(proposals(&[vec![invalid]]).is_err());
}

#[test]
fn cue_preprocessing_uses_the_requested_half_open_timeline_interval() {
    let mut config = ExtractConfig {
        start_ms: 50,
        end_ms: Some(500),
        ..Default::default()
    };
    assert!(!inversion_at(&config, 50).unwrap());
    assert!(!inversion_at(&config, 499).unwrap());
    assert!(inversion_at(&config, 49).is_err());
    assert!(inversion_at(&config, 500).is_err());
    config.timeline = vec![
        nvsf_core::TimelineSegment {
            start_ms: 100,
            end_ms: 200,
            enabled: true,
            invert: false,
        },
        nvsf_core::TimelineSegment {
            start_ms: 200,
            end_ms: 300,
            enabled: true,
            invert: true,
        },
        nvsf_core::TimelineSegment {
            start_ms: 400,
            end_ms: 500,
            enabled: false,
            invert: true,
        },
    ];
    for at in [100, 199] {
        assert!(!inversion_at(&config, at).unwrap());
    }
    for at in [200, 299] {
        assert!(inversion_at(&config, at).unwrap());
    }
    for at in [50, 99, 300, 399, 400, 499, 500] {
        assert!(inversion_at(&config, at).is_err(), "{at}");
    }
    config.timeline[1].start_ms = 199;
    assert!(inversion_at(&config, 250).is_err());
}

#[test]
fn invalid_recognition_masks_are_rejected_before_loading_native_resources() {
    let directory = tempfile::tempdir().unwrap();
    let paths = Paths::new(Some(directory.path())).unwrap();
    let missing = directory.path().join("missing.mp4");
    for exclusions in [
        vec![Rect::default(); 33],
        vec![Rect {
            x: f64::NAN,
            ..Rect::default()
        }],
    ] {
        let error = recognize_cue_with_preprocessing(
            &paths,
            &missing,
            0,
            Rect::default(),
            "en",
            &exclusions,
            true,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("32 exclusion") || error.contains("region must be finite"));
    }
}

#[test]
fn recognition_crops_rotated_canvas_before_mask_and_inversion() {
    use image::{Rgb, RgbImage};

    let red = Rgb([255, 0, 0]);
    let blue = Rgb([0, 0, 255]);
    let mut frame = RgbImage::from_pixel(80, 40, blue);
    for y in 0..10 {
        for x in 0..20 {
            frame.put_pixel(x, y, red);
        }
    }

    for (rotation_deg, region) in [
        (0.0, rect(0.0, 0.0, 0.25, 0.25)),
        (90.0, rect(0.75, 0.0, 0.25, 0.25)),
        (-90.0, rect(0.0, 0.75, 0.25, 0.25)),
    ] {
        let crop = recognition_crop(
            &frame,
            region,
            CuePreprocessing {
                exclusions: &[],
                invert: false,
                rotation_deg,
            },
        )
        .unwrap();
        assert_eq!(
            crop.dimensions(),
            if rotation_deg == 0.0 { (20, 10) } else { (10, 20) }
        );
        assert!(crop.pixels().all(|pixel| *pixel == red));
    }

    let crop = recognition_crop(
        &frame,
        rect(0.75, 0.0, 0.25, 0.25),
        CuePreprocessing {
            exclusions: &[rect(0.75, 0.0, 0.125, 0.25)],
            invert: true,
            rotation_deg: 90.0,
        },
    )
    .unwrap();
    assert_eq!(crop.get_pixel(0, 0), &Rgb([0, 0, 0]));
    assert_eq!(crop.get_pixel(9, 0), &Rgb([0, 255, 255]));
}
