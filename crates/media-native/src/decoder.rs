use crate::{
    Result,
    color::DisplayScaler,
    fail,
    geometry::{DisplayTransform, display_size},
    timeline::PresentationClock,
};
use ffmpeg::{codec, ffi, media::Type, util::frame::Video};
use ffmpeg_next as ffmpeg;
use image::RgbImage;
use nvsf_core::{
    MediaInfo, Time,
    media_abi::{DecodeBackend, DecodeFallback, MediaDecodeCapabilities, MediaDecodeStatus},
};
use std::{
    collections::VecDeque,
    ffi::OsStr,
    path::{Path, PathBuf},
    ptr,
};

const RING_MAX_FRAMES: usize = 180;
const RING_MAX_BYTES: usize = 256 * 1024 * 1024;
const BACKWARD_PREFILL_MS: u64 = 2500;

pub struct DecodedFrame {
    pub image: RgbImage,
    pub time_ms: u64,
    pub estimated_duration_ms: u64,
}

fn open(path: &Path) -> Result<ffmpeg::format::context::Input> {
    if !path.is_file() {
        return Err(fail("Input must be an existing local file"));
    }
    ffmpeg::init()?;
    let mut opts = ffmpeg::Dictionary::new();
    opts.set("protocol_whitelist", "file");
    opts.set("max_alloc", "268435456");
    Ok(ffmpeg::format::input_with_dictionary(path, opts)?)
}

pub fn probe(path: &Path) -> Result<MediaInfo> {
    let input = open(path)?;
    let stream = input
        .streams()
        .best(Type::Video)
        .ok_or_else(|| fail("Input has no decodable video stream"))?;
    let codec = ffmpeg::codec::context::Context::from_parameters(stream.parameters())?
        .decoder()
        .video()?;
    let tb = stream.time_base();
    let duration_ms = if input.duration() > 0 {
        Some(input.duration() as u64 / 1000)
    } else if stream.duration() > 0 && tb.numerator() > 0 && tb.denominator() > 0 {
        let micros = (i128::from(stream.duration()) * i128::from(tb.numerator()) * 1_000_000)
            / i128::from(tb.denominator());
        u64::try_from((micros / 1_000).max(0))
            .ok()
            .filter(|&ms| ms > 0)
    } else {
        None
    };
    let transform = DisplayTransform::from_stream(&stream)?;
    // SAFETY: stream and input are live; a null frame requests stream/codec SAR only.
    let sar = unsafe {
        ffmpeg::ffi::av_guess_sample_aspect_ratio(
            input.as_ptr().cast_mut(),
            stream.as_ptr().cast_mut(),
            std::ptr::null_mut(),
        )
    };
    let (width, height) = display_size(codec.width(), codec.height(), sar.into())?;
    let (width, height) = transform.dimensions(width, height);
    // SAFETY: input and stream are live; null frame guesses stream nominal FPS safely.
    let guessed = unsafe {
        ffmpeg::ffi::av_guess_frame_rate(
            input.as_ptr().cast_mut(),
            stream.as_ptr().cast_mut(),
            std::ptr::null_mut(),
        )
    };
    let ratio_fps = |num: i32, den: i32| -> Option<f64> {
        if num > 0 && den > 0 {
            let value = f64::from(num) / f64::from(den);
            (value.is_finite() && (0.1..=1000.0).contains(&value)).then_some(value)
        } else {
            None
        }
    };
    let avg = stream.avg_frame_rate();
    let rate = stream.rate();
    let fps = ratio_fps(guessed.num, guessed.den)
        .or_else(|| ratio_fps(avg.numerator(), avg.denominator()))
        .or_else(|| ratio_fps(rate.numerator(), rate.denominator()));
    Ok(MediaInfo {
        width,
        height,
        duration_ms,
        codec: codec.id().name().into(),
        time_base_num: tb.numerator(),
        time_base_den: tb.denominator(),
        subtitle_streams: input
            .streams()
            .filter(|s| s.parameters().medium() == Type::Subtitle)
            .count(),
        rotation: transform.rotation(),
        fps,
    })
}

pub fn decode_with_policy(
    path: &Path,
    start_ms: u64,
    end_ms: Option<u64>,
    include_preroll: bool,
    allow_hardware: bool,
    mut consume: impl FnMut(DecodedFrame) -> Result<bool>,
) -> Result<()> {
    let mut decoder = Decoder::open_with(path, allow_hardware)?;
    if start_ms > 0 && decoder.origin.is_some() {
        decoder.seek(start_ms)?;
    }
    while let Some(frame) = decoder.next()? {
        if frame.at < start_ms && !include_preroll {
            continue;
        }
        if end_ms.is_some_and(|end| frame.at >= end) || !consume(decoder.rgb(&frame, 0)?)? {
            break;
        }
    }
    Ok(())
}

struct TimedFrame {
    raw: Video,
    at: u64,
    duration: u64,
}

fn estimate_frame_bytes(raw: &Video) -> usize {
    let w = raw.width() as usize;
    let h = raw.height() as usize;
    w.saturating_mul(h).saturating_mul(3) / 2
}

#[derive(Default)]
struct PreviewFrames {
    current: Option<TimedFrame>,
    ahead: Option<TimedFrame>,
}

impl PreviewFrames {
    fn can_continue(&self, target: u64) -> bool {
        self.current.as_ref().is_some_and(|current| {
            target.checked_sub(current.at).is_some_and(|gap| {
                gap <= 2000
                    || self.ahead.as_ref().is_some_and(|ahead| {
                        target.checked_sub(ahead.at).is_none_or(|gap| gap <= 2000)
                    })
            })
        })
    }

    fn select(
        &mut self,
        target: u64,
        step: i8,
        mut next: impl FnMut() -> Result<Option<TimedFrame>>,
    ) -> Result<&TimedFrame> {
        let covering = matches!(step, 0 | 2);
        loop {
            if covering
                && self
                    .current
                    .as_ref()
                    .is_some_and(|frame| frame.at == target)
            {
                break;
            }
            let frame = match self.ahead.take() {
                Some(frame) => frame,
                None => match next()? {
                    Some(frame) => frame,
                    None => break,
                },
            };
            let beyond = if step < 0 {
                frame.at >= target
            } else {
                frame.at > target
            };
            if beyond {
                self.ahead = Some(frame);
                break;
            }
            self.current = Some(frame);
        }
        if (step == 1 || (step == -1 && self.current.is_none()))
            && let Some(frame) = self.ahead.take()
        {
            self.current = Some(frame);
        }
        let current = self
            .current
            .as_ref()
            .ok_or_else(|| fail("No frame at the requested presentation time"))?;
        if covering
            && (current.at > target
                || (self.ahead.is_none() && target >= current.at.saturating_add(current.duration)))
        {
            return Err(fail("No frame at the requested presentation time"));
        }
        Ok(current)
    }
}

/// Bounded chronological cache of recently decoded frames so holding Left/Right
/// or scrubbing inside a GOP hits memory instantly without re-seeking FFmpeg.
#[derive(Default)]
struct FrameHistory {
    ring: VecDeque<TimedFrame>,
    bytes: usize,
    eof: bool,
}

impl FrameHistory {
    fn clear(&mut self) {
        self.ring.clear();
        self.bytes = 0;
        self.eof = false;
    }

    fn push(&mut self, frame: &TimedFrame) {
        if self.ring.iter().any(|existing| existing.at == frame.at) {
            return;
        }
        let sz = estimate_frame_bytes(&frame.raw);
        let copy = TimedFrame {
            raw: frame.raw.clone(),
            at: frame.at,
            duration: frame.duration,
        };
        if self.ring.back().is_some_and(|back| copy.at < back.at) {
            let pos = self.ring.partition_point(|existing| existing.at < copy.at);
            self.ring.insert(pos, copy);
        } else {
            self.ring.push_back(copy);
        }
        self.bytes = self.bytes.saturating_add(sz);
        while self.ring.len() > RING_MAX_FRAMES
            || (self.ring.len() > 2 && self.bytes > RING_MAX_BYTES)
        {
            if let Some(evicted) = self.ring.pop_front() {
                self.bytes = self
                    .bytes
                    .saturating_sub(estimate_frame_bytes(&evicted.raw));
            }
        }
    }

    fn covering_index(&self, target: u64) -> Option<usize> {
        let first = self.ring.front()?;
        let last = self.ring.back()?;
        if target < first.at {
            return None;
        }
        if target > last.at && !self.eof && target >= last.at.saturating_add(last.duration) {
            return None;
        }
        let idx = self
            .ring
            .partition_point(|f| f.at <= target)
            .checked_sub(1)?;
        let f = &self.ring[idx];
        if idx + 1 < self.ring.len() || self.eof || target < f.at.saturating_add(f.duration) {
            Some(idx)
        } else {
            None
        }
    }

    fn predecessor_index(&self, target: u64) -> Option<usize> {
        let idx = self.ring.partition_point(|f| f.at < target);
        if idx == 0 {
            return None;
        }
        let cand = idx - 1;
        let f = &self.ring[cand];
        let next_starts = self
            .ring
            .get(cand + 1)
            .map_or(f.at.saturating_add(f.duration), |n| n.at);
        (next_starts >= target || self.eof).then_some(cand)
    }

    fn successor_index(&self, target: u64) -> Option<usize> {
        let idx = self.ring.partition_point(|f| f.at <= target);
        if idx >= self.ring.len() {
            return None;
        }
        let prev_at = idx.checked_sub(1).map(|i| self.ring[i].at);
        (prev_at.is_some_and(|p| p <= target) || self.ring[idx].at.saturating_sub(target) <= 250)
            .then_some(idx)
    }
}

fn hardware_candidates(id: codec::Id, disabled: Option<&OsStr>) -> &'static [ffi::AVHWDeviceType] {
    use ffi::AVHWDeviceType::*;
    if matches!(
        id,
        codec::Id::RAWVIDEO | codec::Id::GIF | codec::Id::APNG | codec::Id::WEBP
    ) || disabled == Some(OsStr::new("1"))
    {
        return &[];
    }
    #[cfg(windows)]
    return &[AV_HWDEVICE_TYPE_D3D11VA, AV_HWDEVICE_TYPE_CUDA];
    #[cfg(target_os = "linux")]
    return &[AV_HWDEVICE_TYPE_CUDA, AV_HWDEVICE_TYPE_VAAPI];
    #[cfg(not(any(windows, target_os = "linux")))]
    &[]
}

fn device_backend(device: ffi::AVHWDeviceType) -> Option<DecodeBackend> {
    use ffi::AVHWDeviceType::*;
    match device {
        AV_HWDEVICE_TYPE_D3D11VA => Some(DecodeBackend::D3d11va),
        AV_HWDEVICE_TYPE_CUDA => Some(DecodeBackend::Cuda),
        AV_HWDEVICE_TYPE_VAAPI => Some(DecodeBackend::Vaapi),
        _ => None,
    }
}

pub(crate) fn decode_capabilities() -> Result<MediaDecodeCapabilities> {
    let codec = ffmpeg::decoder::find(codec::Id::H264).ok_or(ffmpeg::Error::DecoderNotFound)?;
    let mut h264_hardware = Vec::new();
    for index in 0.. {
        // SAFETY: the registered decoder owns a static, null-terminated configuration list.
        let config = unsafe { ffi::avcodec_get_hw_config(codec.as_ptr(), index).as_ref() };
        let Some(config) = config else { break };
        if config.methods & ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0
            && config.pix_fmt != ffi::AVPixelFormat::AV_PIX_FMT_NONE
            && let Some(backend) = device_backend(config.device_type)
            && !h264_hardware.contains(&backend)
        {
            h264_hardware.push(backend);
        }
    }
    Ok(MediaDecodeCapabilities { h264_hardware })
}

struct Hardware {
    device: *mut ffi::AVBufferRef,
    format: ffi::AVPixelFormat,
    software: Video,
}

impl Hardware {
    fn create(config: &ffi::AVCodecHWConfig) -> Option<Self> {
        let mut device = ptr::null_mut();
        // SAFETY: FFmpeg config supplies a device type; defaults are passed for device and options.
        let status = unsafe {
            ffi::av_hwdevice_ctx_create(
                &mut device,
                config.device_type,
                ptr::null(),
                ptr::null_mut(),
                0,
            )
        };
        if status < 0 || device.is_null() {
            return None;
        }
        Some(Self {
            device,
            format: config.pix_fmt,
            software: Video::empty(),
        })
    }

    fn download(&mut self, raw: &mut Video) -> Result<DecodeBackend> {
        // SAFETY: the caller has received a live frame; software is our reusable destination.
        unsafe {
            let source = raw.as_mut_ptr();
            if (*source).hw_frames_ctx.is_null() {
                return if (*source).format == self.format as i32 {
                    Err(fail("Hardware frame is missing its device context"))
                } else {
                    Ok(DecodeBackend::Cpu)
                };
            }
            let backend = match (*source).format {
                format if format == ffi::AVPixelFormat::AV_PIX_FMT_D3D11 as i32 => {
                    DecodeBackend::D3d11va
                }
                format if format == ffi::AVPixelFormat::AV_PIX_FMT_CUDA as i32 => {
                    DecodeBackend::Cuda
                }
                format if format == ffi::AVPixelFormat::AV_PIX_FMT_VAAPI as i32 => {
                    DecodeBackend::Vaapi
                }
                _ => return Err(fail("Unexpected hardware frame pixel format")),
            };
            let dest = self.software.as_mut_ptr();
            if dest.is_null() {
                return Err(fail("Cannot allocate software download frame"));
            }
            ffi::av_frame_unref(dest);
            let status = ffi::av_hwframe_transfer_data(dest, source, 0);
            if status < 0 {
                return Err(ffmpeg::Error::from(status).into());
            }
            // Keep timing, color, aspect ratio and display side data with the downloaded pixels.
            let status = ffi::av_frame_copy_props(dest, source);
            if status < 0 {
                return Err(ffmpeg::Error::from(status).into());
            }
            ffi::av_frame_unref(source);
            ffi::av_frame_move_ref(source, dest);
            Ok(backend)
        }
    }
}

impl Drop for Hardware {
    fn drop(&mut self) {
        // SAFETY: the codec owns a separate reference; Video frees its own AVFrame on drop.
        unsafe { ffi::av_buffer_unref(&mut self.device) };
    }
}

fn open_codec(
    stream: &ffmpeg::Stream<'_>,
    allow_hardware: bool,
) -> Result<(
    ffmpeg::decoder::Video,
    Option<Hardware>,
    Option<DecodeFallback>,
)> {
    let id = stream.parameters().id();
    let codec = ffmpeg::decoder::find(id).ok_or(ffmpeg::Error::DecoderNotFound)?;
    let open_with = |hardware: Option<&Hardware>| -> Result<_> {
        let mut ctx = codec::context::Context::from_parameters(stream.parameters())?;
        let limit = std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) as i32;
        // SAFETY: ctx is exclusively owned and unopened. FFmpeg takes ownership of the new ref.
        unsafe {
            let ctx = &mut *ctx.as_mut_ptr();
            let cpus = ffi::av_cpu_count();
            // FFmpeg auto frame threading uses one extra thread when more than one CPU is visible.
            let auto = if cpus > 1 { cpus.saturating_add(1) } else { 1 };
            ctx.thread_count = if auto <= limit { 0 } else { limit };
            ctx.thread_type = ffi::FF_THREAD_FRAME | ffi::FF_THREAD_SLICE;
            if let Some(hardware) = hardware {
                // FFmpeg's default get_format prefers the attached device, then a software format.
                ctx.hw_device_ctx = ffi::av_buffer_ref(hardware.device);
                if ctx.hw_device_ctx.is_null() {
                    return Err(fail("Cannot retain hardware decode device"));
                }
            }
        }
        Ok(ctx.decoder().open_as(codec)?.video()?)
    };
    let disabled = std::env::var_os("NVSF_DISABLE_HWDECODE");
    let candidates = if allow_hardware {
        hardware_candidates(id, disabled.as_deref())
    } else {
        &[]
    };
    for &device in candidates {
        for index in 0.. {
            // SAFETY: codec is a registered decoder; configs are static and end at null.
            let config = unsafe { ffi::avcodec_get_hw_config(codec.as_ptr(), index).as_ref() };
            let Some(config) = config else { break };
            if config.device_type == device
                && config.methods & ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0
                && let Some(hardware) = Hardware::create(config)
                && let Ok(video) = open_with(Some(&hardware))
            {
                return Ok((video, Some(hardware), None));
            }
        }
    }
    Ok((
        open_with(None)?,
        None,
        (!candidates.is_empty()).then_some(DecodeFallback::HardwareUnavailable),
    ))
}

pub struct Decoder {
    path: PathBuf,
    input: ffmpeg::format::context::Input,
    codec: ffmpeg::decoder::Video,
    hardware: Option<Hardware>,
    status: MediaDecodeStatus,
    scaler: DisplayScaler,
    replay_seek: Option<u64>,
    replay_frames: usize,
    replay_last: Option<(u64, u64)>,
    clock: PresentationClock,
    origin: Option<i64>,
    time_base: ffmpeg::Rational,
    index: usize,
    transform: DisplayTransform,
    stream_sar: ffmpeg::Rational,
    codec_sar: ffmpeg::Rational,
    draining: bool,
    preview_frames: PreviewFrames,
    history: FrameHistory,
}

impl Decoder {
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(path, true)
    }

    fn open_with(path: &Path, allow_hardware: bool) -> Result<Self> {
        let input = open(path)?;
        let stream = input
            .streams()
            .best(Type::Video)
            .ok_or_else(|| fail("No video stream"))?;
        let time_base = stream.time_base();
        let start = stream.start_time();
        let origin = (start != ffmpeg::ffi::AV_NOPTS_VALUE).then_some(start);
        let index = stream.index();
        let transform = DisplayTransform::from_stream(&stream)?;
        // SAFETY: the stream borrows this input; only the rational value is copied.
        let stream_sar = unsafe { (*stream.as_ptr()).sample_aspect_ratio.into() };
        let (codec, hardware, fallback) = open_codec(&stream, allow_hardware)?;
        display_size(codec.width(), codec.height(), ffmpeg::Rational(1, 1))?;
        let codec_sar = codec.aspect_ratio();
        Ok(Self {
            path: path.to_owned(),
            input,
            codec,
            hardware,
            status: MediaDecodeStatus {
                backend: None,
                fallback,
            },
            scaler: DisplayScaler::new()?,
            replay_seek: None,
            replay_frames: 0,
            replay_last: None,
            clock: PresentationClock::new(origin, time_base)?,
            origin,
            time_base,
            index,
            transform,
            stream_sar,
            codec_sar,
            draining: false,
            preview_frames: PreviewFrames::default(),
            history: FrameHistory::default(),
        })
    }

    pub(crate) fn status(&self) -> MediaDecodeStatus {
        self.status
    }

    fn seek(&mut self, at: u64) -> Result<()> {
        let origin = Time::from_pts(
            self.origin
                .ok_or_else(|| fail("Source has no presentation origin"))?,
            i64::from(self.time_base.numerator()),
            i64::from(self.time_base.denominator()),
        )?;
        let timestamp = i64::try_from(at)
            .ok()
            .and_then(|offset| offset.checked_mul(1000))
            .and_then(|offset| origin.micros().checked_add(offset))
            .ok_or_else(|| fail("Seek time overflow"))?;
        self.input.seek(timestamp, ..timestamp)?;
        self.codec.flush();
        self.clock = PresentationClock::new(self.origin, self.time_base)?;
        self.draining = false;
        self.preview_frames = PreviewFrames::default();
        self.replay_seek = Some(at);
        self.replay_frames = 0;
        self.replay_last = None;
        Ok(())
    }

    fn recover_cpu(&mut self) -> Result<()> {
        // Reopen the demuxer and replay the same seek to restore codec and clock state.
        let mut cpu = Self::open_with(&self.path, false)?;
        if let Some(at) = self.replay_seek {
            cpu.origin = self.origin;
            cpu.seek(at)?;
        }
        let mut last = None;
        for _ in 0..self.replay_frames {
            let frame = cpu
                .next_decoded()?
                .ok_or_else(|| fail("CPU decoder ended during replay"))?;
            last = Some((frame.at, frame.duration));
        }
        if last != self.replay_last {
            return Err(fail(
                "CPU decoder did not resume at the same presentation frame",
            ));
        }
        cpu.replay_frames = self.replay_frames;
        cpu.replay_last = last;
        cpu.preview_frames = std::mem::take(&mut self.preview_frames);
        cpu.history.clear();
        cpu.status.fallback = Some(DecodeFallback::DecodeError);
        *self = cpu;
        Ok(())
    }

    fn next(&mut self) -> Result<Option<TimedFrame>> {
        let frame = match self.next_decoded() {
            Err(_) if self.hardware.is_some() => {
                self.status.backend = None;
                self.status.fallback = Some(DecodeFallback::DecodeError);
                self.recover_cpu()?;
                self.next_decoded()?
            }
            result => result?,
        };
        if let Some(frame) = &frame {
            self.replay_frames += 1;
            self.replay_last = Some((frame.at, frame.duration));
            self.history.push(frame);
        } else {
            self.history.eof = true;
        }
        Ok(frame)
    }

    fn next_decoded(&mut self) -> Result<Option<TimedFrame>> {
        loop {
            let mut raw = Video::empty();
            // SAFETY: the wrapper may hold null if FFmpeg could not allocate the frame.
            if unsafe { raw.as_ptr().is_null() } {
                return Err(fail("Cannot allocate decoded video frame"));
            }
            match self.codec.receive_frame(&mut raw) {
                Ok(()) => {
                    let backend = if let Some(hardware) = &mut self.hardware {
                        let backend = hardware.download(&mut raw)?;
                        self.status.fallback = (backend == DecodeBackend::Cpu)
                            .then_some(DecodeFallback::SoftwareFormat);
                        backend
                    } else {
                        DecodeBackend::Cpu
                    };
                    self.status.backend = Some(backend);
                    let pts = raw.timestamp().or_else(|| raw.pts()).ok_or_else(|| {
                        fail("Frame has no presentation timestamp; accurate timing unavailable")
                    })?;
                    self.origin.get_or_insert(pts);
                    if let Some((at, duration)) = self.clock.observe(pts, raw.packet().duration)? {
                        return Ok(Some(TimedFrame { raw, at, duration }));
                    }
                }
                Err(ffmpeg::Error::Eof) => return Ok(None),
                Err(ffmpeg::Error::Other {
                    errno: ffmpeg::util::error::EAGAIN,
                }) => {
                    if self.draining {
                        return Ok(None);
                    }
                    loop {
                        let mut packet = ffmpeg::Packet::empty();
                        match packet.read(&mut self.input) {
                            Ok(()) if packet.stream() == self.index => {
                                self.codec.send_packet(&packet)?;
                                break;
                            }
                            Ok(()) => {}
                            Err(ffmpeg::Error::Eof) => {
                                self.codec.send_eof()?;
                                self.draining = true;
                                break;
                            }
                            Err(error) => return Err(error.into()),
                        }
                    }
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn rgb(&mut self, frame: &TimedFrame, max_width: u32) -> Result<DecodedFrame> {
        let raw = &frame.raw;
        let sar = [self.stream_sar, raw.aspect_ratio(), self.codec_sar]
            .into_iter()
            .find(|sar| sar.numerator() > 0 && sar.denominator() > 0)
            .unwrap_or(ffmpeg::Rational(1, 1));
        let (mut width, mut height) = display_size(raw.width(), raw.height(), sar)?;
        let transform = self.transform.for_frame(raw)?;
        let rotated = matches!(transform.rotation(), 90 | 270);
        if rotated {
            std::mem::swap(&mut width, &mut height);
        }
        if max_width != 0 && width > max_width {
            height = (u64::from(height) * u64::from(max_width) / u64::from(width)).max(1) as u32;
            width = max_width;
        }
        if rotated {
            std::mem::swap(&mut width, &mut height);
        }
        let image = self.scaler.convert(raw, width, height)?;
        Ok(DecodedFrame {
            image: transform.apply(image),
            time_ms: frame.at,
            estimated_duration_ms: frame.duration,
        })
    }

    pub fn preview(&mut self, target: u64, step: i8, max_width: u32) -> Result<DecodedFrame> {
        if !matches!(step, -1..=3) {
            return Err(fail("Preview step must be -1, 0, 1, 2 or 3"));
        }
        // Step 3: fast single-keyframe sample mode for `region_suggest`.
        if step == 3 {
            if self.origin.is_some() {
                self.history.clear();
                self.seek(target)?;
            }
            let frame = self
                .next()?
                .ok_or_else(|| fail("No frame at the requested presentation time"))?;
            return self.rgb(&frame, max_width);
        }
        // Fast path: hit inside the bounded decoded GOP history buffer (zero seek, zero decode).
        // Skip for playback step == 2 when hardware is attached so a failed hardware context
        // still triggers immediate CPU recovery on the next decoded frame.
        let use_history = step != 2 || self.hardware.is_none();
        let hit = if use_history {
            match step {
                -1 => self.history.predecessor_index(target),
                1 => self.history.successor_index(target),
                _ => self.history.covering_index(target),
            }
        } else {
            None
        };
        if let Some(idx) = hit {
            let history = std::mem::take(&mut self.history);
            let res = self.rgb(&history.ring[idx], max_width);
            self.history = history;
            return res;
        }
        let sequential_forward = matches!(step, 1 | 2) && self.preview_frames.can_continue(target);
        if !sequential_forward
            && self.origin.is_some()
            && (target > 0
                || self.preview_frames.current.is_some()
                || self.preview_frames.ahead.is_some())
        {
            // Clear history only on hard jumps outside the cached window.
            let inside_window = self
                .history
                .ring
                .front()
                .zip(self.history.ring.back())
                .is_some_and(|(a, b)| {
                    target + BACKWARD_PREFILL_MS >= a.at && target <= b.at + BACKWARD_PREFILL_MS
                });
            if !inside_window {
                self.history.clear();
            }
            self.seek(if step < 0 {
                target.saturating_sub(BACKWARD_PREFILL_MS)
            } else {
                target
            })?;
        }
        let mut frames = std::mem::take(&mut self.preview_frames);
        let result = match frames.select(target, step, || self.next()) {
            Ok(frame) => self.rgb(frame, max_width),
            Err(error) => Err(error),
        };
        self.preview_frames = frames;
        result
    }
}

#[cfg(test)]
#[path = "decoder_tests.rs"]
mod tests;
