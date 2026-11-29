use super::{PreviewFrames, TimedFrame};
use ffmpeg_next::util::frame::Video;
use std::collections::VecDeque;

fn source(times: &[(u64, u64)]) -> VecDeque<TimedFrame> {
    times
        .iter()
        .map(|&(at, duration)| TimedFrame {
            raw: Video::empty(),
            at,
            duration,
        })
        .collect()
}

#[test]
fn playback_uses_vfr_presentation_intervals_and_reuses_the_retained_frame_window() {
    let mut frames = PreviewFrames::default();
    let mut source = source(&[(0, 33), (33, 20), (200, 50)]);
    let mut reads = 0;
    for (target, expected, expected_reads) in [
        (0, 0, 1),
        (1, 0, 2),
        (32, 0, 2),
        (33, 33, 2),
        (34, 33, 3),
        (80, 33, 3),
        (80, 33, 3),
        (199, 33, 3),
        (200, 200, 3),
        (249, 200, 4),
    ] {
        let frame = frames
            .select(target, 2, || {
                reads += 1;
                Ok(source.pop_front())
            })
            .unwrap();
        assert_eq!(frame.at, expected, "target={target}");
        assert!(frame.at <= target, "A future frame was displayed early");
        assert_eq!(reads, expected_reads, "target={target}");
    }
    assert!(frames.select(250, 2, || Ok(source.pop_front())).is_err());
    assert!(source.is_empty());
}

#[test]
fn a_long_known_interval_and_its_following_frame_continue_without_a_seek() {
    let mut frames = PreviewFrames::default();
    let mut source = source(&[(0, 40), (5000, 40), (5040, 40)]);
    assert_eq!(
        frames.select(1, 2, || Ok(source.pop_front())).unwrap().at,
        0
    );
    assert!(frames.can_continue(3000));
    assert!(frames.can_continue(5000));
    assert!(frames.can_continue(6000));
    assert!(!frames.can_continue(10_000));
    assert_eq!(
        frames
            .select(4999, 2, || panic!(
                "Known interval must reuse retained frames"
            ))
            .unwrap()
            .at,
        0
    );
    assert_eq!(
        frames
            .select(5000, 2, || panic!(
                "Exact lookahead frame must already be retained"
            ))
            .unwrap()
            .at,
        5000
    );
    assert!(!frames.can_continue(4999), "Backward targets need a seek");
    assert_eq!(
        frames
            .select(5001, 2, || Ok(source.pop_front()))
            .unwrap()
            .at,
        5000
    );
}

#[test]
fn frame_steps_remain_strictly_adjacent_and_covering_requests_reject_missing_frames() {
    for (target, step, expected) in [
        (0, -1, Some(0)),
        (0, 1, Some(33)),
        (33, -1, Some(0)),
        (33, 1, Some(200)),
        (80, -1, Some(33)),
        (80, 0, Some(33)),
        (80, 1, Some(200)),
        (80, 2, Some(33)),
        (200, -1, Some(33)),
        (200, 1, Some(200)),
        (249, 0, Some(200)),
        (249, 2, Some(200)),
        (250, 0, None),
        (250, 2, None),
    ] {
        let mut frames = PreviewFrames::default();
        let mut source = source(&[(0, 33), (33, 20), (200, 50)]);
        assert_eq!(
            frames
                .select(target, step, || Ok(source.pop_front()))
                .ok()
                .map(|frame| frame.at),
            expected,
            "target={target}, step={step}"
        );
    }
    for step in [0, 2] {
        let mut frames = PreviewFrames::default();
        let mut source = source(&[(50, 40)]);
        assert!(frames.select(49, step, || Ok(source.pop_front())).is_err());
        assert!(
            PreviewFrames::default()
                .select(0, step, || Ok(None))
                .is_err()
        );
    }
}
