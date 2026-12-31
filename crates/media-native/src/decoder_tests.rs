use super::{Decoder, Hardware, PreviewFrames, TimedFrame, hardware_candidates};
use ffmpeg_next::{
    codec::Id,
    ffi::{AVHWDeviceType::*, AVPixelFormat::AV_PIX_FMT_YUV444P},
    util::frame::Video,
};
use nvsf_core::media_abi::{DecodeBackend, DecodeFallback};
use std::{collections::VecDeque, ffi::OsStr, ptr};

#[test]
fn linked_h264_decoder_exposes_the_packaged_preview_accelerators() {
    let codec =
        ffmpeg_next::decoder::find(Id::H264).expect("The packaged H.264 decoder is required");
    let mut devices = Vec::new();
    for index in 0.. {
        // SAFETY: the registered decoder owns a static, null-terminated configuration list.
        let config =
            unsafe { ffmpeg_next::ffi::avcodec_get_hw_config(codec.as_ptr(), index).as_ref() };
        let Some(config) = config else { break };
        if config.methods & ffmpeg_next::ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0
            && config.pix_fmt != ffmpeg_next::ffi::AVPixelFormat::AV_PIX_FMT_NONE
        {
            devices.push(config.device_type);
        }
    }
    #[cfg(target_os = "linux")]
    let required = &[AV_HWDEVICE_TYPE_CUDA, AV_HWDEVICE_TYPE_VAAPI][..];
    #[cfg(windows)]
    let required = &[AV_HWDEVICE_TYPE_D3D11VA][..];
    #[cfg(not(any(windows, target_os = "linux")))]
    let required = &[][..];
    for device in required {
        assert!(
            devices.contains(device),
            "The linked H.264 decoder lacks packaged preview backend {device:?}; available={devices:?}"
        );
    }
}

#[test]
fn platform_probe_order_and_opt_out_do_not_depend_on_installed_drivers() {
    #[cfg(windows)]
    let expected = &[AV_HWDEVICE_TYPE_D3D11VA, AV_HWDEVICE_TYPE_CUDA][..];
    #[cfg(target_os = "linux")]
    let expected = &[AV_HWDEVICE_TYPE_CUDA, AV_HWDEVICE_TYPE_VAAPI][..];
    #[cfg(not(any(windows, target_os = "linux")))]
    let expected = &[][..];
    assert_eq!(hardware_candidates(Id::H264, None), expected);
    assert_eq!(
        hardware_candidates(Id::H264, Some(OsStr::new("0"))),
        expected
    );
    assert!(hardware_candidates(Id::H264, Some(OsStr::new("1"))).is_empty());
    assert!(hardware_candidates(Id::RAWVIDEO, None).is_empty());
}

#[test]
fn cpu_recovery_replays_a_seek_without_emitting_a_frame_twice() -> crate::Result<()> {
    let path = std::env::temp_dir().join(format!("nvsf-cpu-recovery-{}.y4m", std::process::id()));
    let mut bytes = b"YUV4MPEG2 W4 H2 F25:1 Ip A1:1 C444\n".to_vec();
    for luma in [32, 64, 96, 128, 160] {
        bytes.extend_from_slice(b"FRAME\n");
        bytes.extend_from_slice(&[luma; 8]);
        bytes.extend_from_slice(&[128; 16]);
    }
    std::fs::write(&path, bytes).map_err(|error| crate::fail(error.to_string()))?;
    let result = (|| {
        let mut decoder = Decoder::open(&path)?;
        assert!(decoder.hardware.is_none());
        assert_eq!(decoder.status().backend, None);
        decoder.preview(0, 2, 0)?;
        assert_eq!(decoder.status().backend, Some(DecodeBackend::Cpu));
        assert_eq!(decoder.status().fallback, None);
        decoder.seek(80)?;
        assert_eq!(decoder.preview(81, 2, 0)?.time_ms, 80);
        // Force the missing-device error on a real decoded frame without depending on a GPU.
        decoder.hardware = Some(Hardware {
            device: ptr::null_mut(),
            format: AV_PIX_FMT_YUV444P,
            software: Video::empty(),
        });
        assert_eq!(decoder.status().backend, Some(DecodeBackend::Cpu));
        assert_eq!(decoder.preview(119, 2, 0)?.time_ms, 80);
        assert_eq!(decoder.preview(120, 2, 0)?.time_ms, 120);
        assert_eq!(decoder.preview(121, 2, 0)?.time_ms, 120);
        assert!(decoder.hardware.is_none());
        assert_eq!(decoder.status().backend, Some(DecodeBackend::Cpu));
        assert_eq!(decoder.status().fallback, Some(DecodeFallback::DecodeError));
        let frame = decoder.preview(160, 2, 0)?;
        let expected = Decoder::open(&path)?.preview(160, 0, 0)?;
        assert_eq!(frame.time_ms, expected.time_ms);
        assert_eq!(frame.image, expected.image);
        assert_eq!(decoder.status().fallback, Some(DecodeFallback::DecodeError));
        Ok(())
    })();
    std::fs::remove_file(path).map_err(|error| crate::fail(error.to_string()))?;
    result
}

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

#[test]
fn backward_step_after_forward_seek_decodes_predecessor_instead_of_stale_history()
-> crate::Result<()> {
    let path = std::env::temp_dir().join(format!("nvsf-seek-history-{}.y4m", std::process::id()));
    let mut bytes = b"YUV4MPEG2 W4 H2 F10:1 Ip A1:1 C444\n".to_vec();
    for index in 0..12u8 {
        bytes.extend_from_slice(b"FRAME\n");
        bytes.extend_from_slice(&[20 + index * 15; 8]);
        bytes.extend_from_slice(&[128; 16]);
    }
    std::fs::write(&path, bytes).map_err(|error| crate::fail(error.to_string()))?;
    let result = (|| {
        let mut decoder = Decoder::open(&path)?;
        assert_eq!(decoder.preview(0, 0, 0)?.time_ms, 0);
        assert_eq!(decoder.preview(0, 1, 0)?.time_ms, 100);
        assert_eq!(decoder.preview(100, 1, 0)?.time_ms, 200);
        assert_eq!(decoder.preview(1000, 0, 0)?.time_ms, 1000);
        assert_eq!(decoder.preview(1000, -1, 0)?.time_ms, 900);
        assert_eq!(decoder.preview(900, 1, 0)?.time_ms, 1000);
        Ok(())
    })();
    std::fs::remove_file(path).map_err(|error| crate::fail(error.to_string()))?;
    result
}
