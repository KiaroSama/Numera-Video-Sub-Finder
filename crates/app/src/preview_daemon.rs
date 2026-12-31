use crate::{
    AppError, Paths, Result, fail,
    media::{DecodedFrame, MediaRuntime, MediaSession},
    worker::process,
};
use image::{
    ExtendedColorType, ImageEncoder, RgbImage,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[path = "preview_diagnostics.rs"]
mod diagnostics;

const REQUEST: &[u8; 8] = b"NVSFPQ1\0";
const PNG: &[u8; 8] = b"NVSFPRV1";
const JPEG: &[u8; 8] = b"NVSFPRV2";
const RAW_RGBA: &[u8; 8] = b"NVSFRGB1";
const THUMBNAIL_STEP: i8 = 3;
const RAW_STEP: i8 = 4;
const ERROR: &[u8; 8] = b"NVSFERR1";
const PAYLOAD_LIMIT: usize = 16 * 1024 * 1024;
const ERROR_LIMIT: usize = nvsf_core::media_abi::MAX_ERROR_BYTES;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Request {
    time_ms: u64,
    step: i8,
    fast: bool,
}

impl Request {
    fn new(time_ms: u64, step: i8, fast: bool) -> Result<Self> {
        if !matches!(step, -1..=RAW_STEP) {
            return Err(fail("Preview step must be -1, 0, 1, 2, 3 or 4"));
        }
        if time_ms > 359_999_999_999 {
            return Err(fail("Invalid preview timestamp"));
        }
        Ok(Self {
            time_ms,
            step,
            fast,
        })
    }

    fn jpeg_quality(self) -> Option<u8> {
        match self.step {
            THUMBNAIL_STEP => Some(70),
            2 => Some(78),
            0 if self.fast => Some(78),
            -1 | 1 if self.fast => Some(84),
            _ => None,
        }
    }

    fn is_raw_rgba(self) -> bool {
        self.step == RAW_STEP || (self.fast && self.step == 5)
    }

    fn max_width(self) -> u32 {
        if self.step == THUMBNAIL_STEP {
            240
        } else if self.is_raw_rgba() || self.jpeg_quality().is_some() {
            1280
        } else {
            0
        }
    }

    fn bytes(self) -> [u8; 18] {
        let mut bytes = [0; 18];
        bytes[..8].copy_from_slice(REQUEST);
        bytes[8..16].copy_from_slice(&self.time_ms.to_le_bytes());
        bytes[16] = self.step as u8;
        bytes[17] = u8::from(self.fast);
        bytes
    }

    #[cfg(test)]
    fn read(reader: &mut impl Read) -> Result<Option<Self>> {
        Self::read_with_substep(reader).map(|opt| opt.map(|(req, _)| req))
    }

    fn read_with_substep(reader: &mut impl Read) -> Result<Option<(Self, i8)>> {
        let mut magic = [0; 8];
        if reader.read(&mut magic[..1])? == 0 {
            return Ok(None);
        }
        reader.read_exact(&mut magic[1..])?;
        let mut time = [0; 8];
        reader.read_exact(&mut time)?;
        let mut flags = [0; 2];
        reader.read_exact(&mut flags)?;
        let step = flags[0] as i8;
        if &magic != REQUEST
            || (step != RAW_STEP && flags[1] > 1)
            || (step == RAW_STEP && flags[1] > 3)
        {
            return Err(fail("Invalid preview request header"));
        }
        let substep = if step == RAW_STEP {
            flags[1] as i8 - 1
        } else {
            step
        };
        let fast = step != RAW_STEP && flags[1] == 1;
        let req = Self::new(u64::from_le_bytes(time), step, fast)?;
        Ok(Some((req, substep)))
    }
}

#[derive(Debug)]
pub struct Packet {
    header: [u8; 24],
    payload: Vec<u8>,
}

impl Packet {
    pub fn new(time_ms: u64, duration_ms: u64, fast: bool, payload: Vec<u8>) -> Self {
        let mut packet = Self {
            header: [0; 24],
            payload,
        };
        packet.set_header(time_ms, duration_ms, fast);
        packet
    }

    fn set_header(&mut self, time_ms: u64, duration_ms: u64, jpeg: bool) {
        self.header[..8].copy_from_slice(if jpeg { JPEG } else { PNG });
        self.header[8..16].copy_from_slice(&time_ms.to_le_bytes());
        self.header[16..].copy_from_slice(&duration_ms.to_le_bytes());
    }

    pub fn into_ipc(self) -> Vec<u8> {
        [self.header.as_slice(), self.payload.as_slice()].concat()
    }

    pub fn is_raw_rgba(&self) -> bool {
        &self.header[..8] == RAW_RGBA
    }

    pub fn time_ms(&self) -> u64 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.header[8..16]);
        u64::from_le_bytes(b)
    }

    pub fn duration_ms(&self) -> u64 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.header[16..24]);
        u64::from_le_bytes(b)
    }

    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    pub fn set_raw_header(&mut self, time_ms: u64, duration_ms: u64) {
        self.header[..8].copy_from_slice(RAW_RGBA);
        self.header[8..16].copy_from_slice(&time_ms.to_le_bytes());
        self.header[16..].copy_from_slice(&duration_ms.to_le_bytes());
    }

    fn write(&self, writer: &mut impl Write) -> Result<()> {
        writer.write_all(&self.header)?;
        writer.write_all(&(self.payload.len() as u32).to_le_bytes())?;
        writer.write_all(&self.payload)?;
        writer.flush()?;
        Ok(())
    }

    fn read(reader: &mut impl Read) -> Result<Self> {
        let mut header = [0; 24];
        reader.read_exact(&mut header[..8])?;
        match &header[..8] {
            magic if magic == ERROR => {
                let message = read_payload(reader, ERROR_LIMIT)?;
                let message =
                    String::from_utf8(message).map_err(|_| fail("Invalid preview error text"))?;
                Err(fail(message))
            }
            magic if magic == PNG || magic == JPEG || magic == RAW_RGBA => {
                reader.read_exact(&mut header[8..])?;
                Ok(Self {
                    header,
                    payload: read_payload(reader, PAYLOAD_LIMIT)?,
                })
            }
            _ => Err(fail("Invalid preview reply header")),
        }
    }
}

fn read_payload(reader: &mut impl Read, limit: usize) -> Result<Vec<u8>> {
    let mut length = [0; 4];
    reader.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if !(1..=limit).contains(&length) {
        return Err(fail("Preview reply exceeds payload bound"));
    }
    let mut payload = vec![0; length];
    reader.read_exact(&mut payload)?;
    Ok(payload)
}

fn write_error(writer: &mut impl Write, message: &str) -> Result<()> {
    let end = message.floor_char_boundary(ERROR_LIMIT.min(message.len()));
    writer.write_all(ERROR)?;
    writer.write_all(&(end as u32).to_le_bytes())?;
    writer.write_all(&message.as_bytes()[..end])?;
    writer.flush()?;
    Ok(())
}

pub struct PreviewDaemon {
    path: PathBuf,
    child: process::Process,
    replies: Option<mpsc::Receiver<Result<Packet>>>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl PreviewDaemon {
    pub fn spawn(paths: &Paths, path: &Path) -> Result<Self> {
        let path = path.canonicalize()?;
        if !path.is_file() {
            return Err(fail("Preview needs a regular local source"));
        }
        let mut command = Command::new(process::executable()?);
        command
            .args(["worker", "preview-daemon", "--input"])
            .arg(&path)
            .arg("--data-root")
            .arg(&paths.root)
            .env("NVSF_RUNTIME_ROOT", &paths.runtimes)
            .env("OMP_NUM_THREADS", "2")
            .stdout(Stdio::piped());
        let mut child = process::Process::spawn(&mut command)?;
        let mut stdout = io::BufReader::new(child.stdout()?);
        let (send, replies) = mpsc::sync_channel(1);
        let reader = std::thread::Builder::new()
            .name("preview-daemon-replies".into())
            .spawn(move || {
                loop {
                    let packet = Packet::read(&mut stdout);
                    let failed = packet.is_err();
                    if send.send(packet).is_err() || failed {
                        break;
                    }
                }
            })?;
        Ok(Self {
            path,
            child,
            replies: Some(replies),
            reader: Some(reader),
        })
    }

    pub fn matches(&self, path: &Path) -> bool {
        self.path == path
    }

    pub fn request(
        &mut self,
        time_ms: u64,
        step: i8,
        fast: bool,
        cancel: &AtomicBool,
    ) -> Result<Packet> {
        let request = Request::new(time_ms, step, fast)?;
        let expected_magic = if request.is_raw_rgba() {
            RAW_RGBA
        } else if request.jpeg_quality().is_some() {
            JPEG
        } else {
            PNG
        };
        if cancel.load(Ordering::Acquire) {
            return Err(AppError::Cancelled);
        }
        self.child.request_pipe()?.write_all(&request.bytes())?;
        let deadline = Instant::now() + Duration::from_secs(60);
        let replies = self
            .replies
            .as_ref()
            .ok_or_else(|| fail("Preview daemon has stopped"))?;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(AppError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(fail("Preview daemon did not reply within 60 seconds"));
            }
            match replies.recv_timeout(Duration::from_millis(10)) {
                Ok(packet) => {
                    let packet = packet?;
                    if &packet.header[..8] != expected_magic {
                        return Err(fail("Preview daemon returned the wrong image format"));
                    }
                    return Ok(packet);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(fail("Preview daemon stopped without a reply"));
                }
            }
        }
    }

    pub fn thumbnail(&mut self, time_ms: u64, cancel: &AtomicBool) -> Result<Packet> {
        self.request(time_ms, THUMBNAIL_STEP, false, cancel)
    }

    /// Fetch a decoded frame as raw RGBA pixels (`width_u32 || height_u32 || rgba`)
    /// for zero-encode GPU texture upload via `wgpu`.
    pub fn request_raw_rgba(
        &mut self,
        time_ms: u64,
        decode_step: i8,
        cancel: &AtomicBool,
    ) -> Result<(u64, u64, u32, u32, Vec<u8>)> {
        if !matches!(decode_step, -1..=2) {
            return Err(fail("Raw preview decode step must be -1, 0, 1 or 2"));
        }
        // Encode actual decode_step in the `fast` byte when using RAW_STEP: 0..=3 maps to -1..=2.
        if time_ms > 359_999_999_999 {
            return Err(fail("Invalid preview timestamp"));
        }
        if cancel.load(Ordering::Acquire) {
            return Err(AppError::Cancelled);
        }
        let mut wire = [0u8; 18];
        wire[..8].copy_from_slice(REQUEST);
        wire[8..16].copy_from_slice(&time_ms.to_le_bytes());
        wire[16] = RAW_STEP as u8;
        wire[17] = (decode_step + 1) as u8;
        self.child.request_pipe()?.write_all(&wire)?;
        let deadline = Instant::now() + Duration::from_secs(60);
        let replies = self
            .replies
            .as_ref()
            .ok_or_else(|| fail("Preview daemon has stopped"))?;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(AppError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(fail("Preview daemon did not reply within 60 seconds"));
            }
            match replies.recv_timeout(Duration::from_millis(5)) {
                Ok(packet) => {
                    let packet = packet?;
                    if !packet.is_raw_rgba() || packet.payload.len() < 8 {
                        return Err(fail("Preview daemon returned unexpected raw format"));
                    }
                    let w = u32::from_le_bytes([
                        packet.payload[0],
                        packet.payload[1],
                        packet.payload[2],
                        packet.payload[3],
                    ]);
                    let h = u32::from_le_bytes([
                        packet.payload[4],
                        packet.payload[5],
                        packet.payload[6],
                        packet.payload[7],
                    ]);
                    let rgba = packet.payload[8..].to_vec();
                    let expected = (w as usize)
                        .checked_mul(h as usize)
                        .and_then(|px| px.checked_mul(4))
                        .ok_or_else(|| fail("Raw frame dimensions overflow"))?;
                    if rgba.len() != expected {
                        return Err(fail("Raw frame byte length mismatch"));
                    }
                    return Ok((packet.time_ms(), packet.duration_ms(), w, h, rgba));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(fail("Preview daemon stopped without a reply"));
                }
            }
        }
    }
}

impl Drop for PreviewDaemon {
    fn drop(&mut self) {
        self.replies.take();
        if self.child.finish_preview().is_ok()
            && let Some(reader) = self.reader.take()
        {
            let _ = reader.join();
        }
    }
}

/// Hidden worker entry. The owner guard starts before FFmpeg is loaded.
pub fn run(path: &Path, data_root: Option<&Path>) -> Result<()> {
    process::guard_parent_pipe(true)?;
    let paths = Paths::new(data_root)?;
    let log = crate::logging::Log::new(&paths, "nvsf-preview-daemon");
    log.event("INFO", "PREVIEW", "Starting persistent preview worker");
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut work = || -> Result<()> {
        let runtime = MediaRuntime::load(&paths)?;
        let mut session = MediaSession::open(&runtime, path)?;
        let mut packet = Packet::new(0, 0, false, Vec::new());
        let mut diagnostics = diagnostics::DecodeDiagnostics::default();
        while let Some((request, raw_substep)) = Request::read_with_substep(&mut input)? {
            // The native ABI keeps its existing seek modes; thumbnail scaling happens in the decoder.
            let step = if request.step == THUMBNAIL_STEP {
                0
            } else if request.step == RAW_STEP {
                raw_substep
            } else {
                request.step
            };
            let frame = session.frame(request.time_ms, step, request.max_width());
            diagnostics.observe(session.decode_status(), &log);
            let frame = frame?;
            encode_frame(&frame, request, &mut packet)?;
            packet.write(&mut output)?;
        }
        Ok(())
    };
    if let Err(error) = work() {
        log.event(
            "WARNING",
            "PREVIEW",
            "Preview worker stopped after a request failed",
        );
        return write_error(&mut output, &error.to_string());
    }
    log.event("INFO", "PREVIEW", "Preview worker stopped");
    Ok(())
}

fn encode_frame(frame: &DecodedFrame, request: Request, packet: &mut Packet) -> Result<()> {
    if request.is_raw_rgba() {
        packet.set_raw_header(frame.time_ms, frame.estimated_duration_ms);
        return encode_raw_rgba(&frame.image, request.max_width(), &mut packet.payload);
    }
    let jpeg_quality = request.jpeg_quality();
    packet.set_header(
        frame.time_ms,
        frame.estimated_duration_ms,
        jpeg_quality.is_some(),
    );
    encode(
        &frame.image,
        request.max_width(),
        jpeg_quality,
        &mut packet.payload,
    )
}

fn encode_raw_rgba(rgb: &RgbImage, max_width: u32, bytes: &mut Vec<u8>) -> Result<()> {
    let resized;
    let rgb = if max_width != 0 && rgb.width() > max_width {
        let height =
            (u64::from(rgb.height()) * u64::from(max_width) / u64::from(rgb.width())).max(1) as u32;
        resized = image::imageops::resize(
            rgb,
            max_width,
            height,
            image::imageops::FilterType::Triangle,
        );
        &resized
    } else {
        rgb
    };
    let (w, h) = (rgb.width(), rgb.height());
    let total = 8usize.saturating_add((w as usize).saturating_mul(h as usize).saturating_mul(4));
    if total > PAYLOAD_LIMIT {
        return Err(fail("Raw preview exceeds 16MiB IPC bound"));
    }
    bytes.clear();
    bytes.reserve(total);
    bytes.extend_from_slice(&w.to_le_bytes());
    bytes.extend_from_slice(&h.to_le_bytes());
    for px in rgb.as_raw().as_chunks::<3>().0 {
        bytes.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    Ok(())
}

fn encode(
    rgb: &RgbImage,
    max_width: u32,
    jpeg_quality: Option<u8>,
    bytes: &mut Vec<u8>,
) -> Result<()> {
    let resized;
    let rgb = if max_width != 0 && rgb.width() > max_width {
        let height =
            (u64::from(rgb.height()) * u64::from(max_width) / u64::from(rgb.width())).max(1) as u32;
        resized = image::imageops::resize(
            rgb,
            max_width,
            height,
            image::imageops::FilterType::Triangle,
        );
        &resized
    } else {
        rgb
    };
    bytes.clear();
    let result = if let Some(quality) = jpeg_quality {
        JpegEncoder::new_with_quality(&mut *bytes, quality).encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
    } else {
        PngEncoder::new(&mut *bytes).write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
    };
    result.map_err(|error| fail(format!("Cannot encode preview: {error}")))?;
    if bytes.len() > PAYLOAD_LIMIT {
        return Err(fail("Preview exceeds 8MiB IPC bound"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn binary_requests_round_trip_and_reject_bad_flags() {
        let request = Request::new(1234, 2, true).unwrap();
        let mut bytes = request.bytes();
        assert_eq!(&bytes[..8], b"NVSFPQ1\0");
        assert_eq!(Request::read(&mut &bytes[..]).unwrap(), Some(request));
        assert!(Request::read(&mut &bytes[..17]).is_err());
        bytes[17] = 2;
        assert!(Request::read(&mut &bytes[..]).is_err());
        assert_eq!(Request::read(&mut &[][..]).unwrap(), None);
    }

    #[test]
    fn worker_and_ipc_use_different_success_headers() {
        for (fast, magic) in [(false, b"NVSFPRV1"), (true, b"NVSFPRV2")] {
            let original = Packet::new(300, 42, fast, vec![1, 2, 3]);
            let mut wire = Vec::new();
            original.write(&mut wire).unwrap();
            assert_eq!(&wire[..8], magic);
            assert_eq!(&wire[24..28], &3u32.to_le_bytes());
            let packet = Packet::read(&mut &wire[..]).unwrap();
            let ipc = packet.into_ipc();
            assert_eq!(&ipc[..24], &wire[..24]);
            assert_eq!(&ipc[24..], &[1, 2, 3]);
        }
    }

    #[test]
    fn error_frames_preserve_utf8_and_reject_oversized_replies() {
        let mut wire = Vec::new();
        write_error(&mut wire, "Cannot decode: فارسی").unwrap();
        assert_eq!(&wire[..8], b"NVSFERR1");
        assert!(
            Packet::read(&mut &wire[..])
                .unwrap_err()
                .to_string()
                .contains("فارسی")
        );
        wire[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            Packet::read(&mut &wire[..])
                .unwrap_err()
                .to_string()
                .contains("bound")
        );
    }

    #[test]
    fn thumbnail_keeps_jpeg_framing_and_caps_width() {
        let request = Request::new(1234, 3, false).unwrap();
        let bytes = request.bytes();
        assert_eq!(bytes[16], 3);
        assert_eq!(Request::read(&mut bytes.as_slice()).unwrap(), Some(request));
        for (width, height, expected) in [(640, 360, (240, 135)), (160, 90, (160, 90))] {
            let frame = DecodedFrame {
                time_ms: 1220,
                estimated_duration_ms: 40,
                image: RgbImage::from_pixel(width, height, image::Rgb([12, 34, 56])),
            };
            let mut wire = Vec::new();
            let mut packet = Packet::new(0, 0, false, Vec::new());
            encode_frame(&frame, request, &mut packet).unwrap();
            packet.write(&mut wire).unwrap();
            assert_eq!(&wire[..8], b"NVSFPRV2");
            assert_eq!(&wire[8..16], &1220u64.to_le_bytes());
            assert_eq!(&wire[16..24], &40u64.to_le_bytes());
            let ipc = Packet::read(&mut wire.as_slice()).unwrap().into_ipc();
            assert_eq!(&ipc[..24], &wire[..24]);
            assert_eq!(
                &wire[24..28],
                &u32::try_from(ipc.len() - 24).unwrap().to_le_bytes()
            );
            assert_eq!(
                image::guess_format(&ipc[24..]).unwrap(),
                image::ImageFormat::Jpeg
            );
            let decoded = image::load_from_memory(&ipc[24..]).unwrap();
            assert_eq!((decoded.width(), decoded.height()), expected);
        }
    }

    #[test]
    fn motion_and_stills_reuse_output_without_mixing_payloads() {
        assert_eq!(Request::new(0, 0, true).unwrap().jpeg_quality(), Some(78));
        let mut packet = Packet::new(0, 0, false, Vec::with_capacity(64 * 1024));
        let capacity = packet.payload.capacity();
        for (width, target) in [(1920u32, 1280u32), (640, 640)] {
            let frame = DecodedFrame {
                time_ms: 0,
                estimated_duration_ms: 40,
                image: RgbImage::from_pixel(width, 60, image::Rgb([12, 34, 56])),
            };
            encode_frame(&frame, Request::new(0, 2, false).unwrap(), &mut packet).unwrap();
            assert_eq!(&packet.header[..8], JPEG);
            assert_eq!(
                image::guess_format(&packet.payload).unwrap(),
                image::ImageFormat::Jpeg
            );
            assert!(packet.payload.ends_with(&[0xff, 0xd9]));
            let decoded = image::ImageReader::new(Cursor::new(&packet.payload))
                .with_guessed_format()
                .unwrap()
                .decode()
                .unwrap();
            assert_eq!(
                (decoded.width(), decoded.height()),
                (target, 60 * target / width)
            );
            for step in [0, 1] {
                encode_frame(&frame, Request::new(0, step, false).unwrap(), &mut packet).unwrap();
                assert_eq!(&packet.header[..8], PNG);
                let decoded = image::load_from_memory(&packet.payload)
                    .unwrap()
                    .into_rgb8();
                assert_eq!(decoded, frame.image);
            }
            assert_eq!(packet.payload.capacity(), capacity);
        }
    }

    #[test]
    fn packet_raw_rgba_wire_helpers_and_request_guards() {
        assert!(Request::new(0, -2, false).is_err());
        assert!(Request::new(0, 5, false).is_err());
        assert!(Request::new(360_000_000_000, 0, false).is_err());
        assert_eq!(Request::new(100, 4, false).unwrap().step, 4);

        let mut pkt = Packet::new(0, 0, false, vec![1, 2, 3, 4]);
        pkt.set_raw_header(1234, 56);
        assert!(pkt.is_raw_rgba());
        assert_eq!(pkt.time_ms(), 1234);
        assert_eq!(pkt.duration_ms(), 56);
        assert_eq!(pkt.payload(), &[1, 2, 3, 4]);

        let mut wire = Vec::new();
        pkt.write(&mut wire).unwrap();
        let read_back = Packet::read(&mut wire.as_slice()).unwrap();
        assert!(read_back.is_raw_rgba());
        assert_eq!(read_back.time_ms(), 1234);
        assert_eq!(read_back.duration_ms(), 56);

        let mut err_wire = Vec::new();
        err_wire.extend_from_slice(ERROR);
        err_wire.extend_from_slice(&5u32.to_le_bytes());
        err_wire.extend_from_slice(b"boom!");
        assert!(
            Packet::read(&mut err_wire.as_slice())
                .unwrap_err()
                .to_string()
                .contains("boom!")
        );

        let mut bad_utf8 = Vec::new();
        bad_utf8.extend_from_slice(ERROR);
        bad_utf8.extend_from_slice(&2u32.to_le_bytes());
        bad_utf8.extend_from_slice(&[0xff, 0xfe]);
        assert!(Packet::read(&mut bad_utf8.as_slice()).is_err());

        assert!(Packet::read(&mut b"BADMAGIC".as_slice()).is_err());

        // encode_raw_rgba exact size and downscaled width
        let img = RgbImage::from_pixel(12, 6, image::Rgb([10, 20, 30]));
        let mut raw = Vec::new();
        encode_raw_rgba(&img, 0, &mut raw).unwrap();
        assert_eq!(raw.len(), 8 + 12 * 6 * 4);
        assert_eq!(u32::from_le_bytes(raw[0..4].try_into().unwrap()), 12);
        assert_eq!(u32::from_le_bytes(raw[4..8].try_into().unwrap()), 6);
        assert_eq!(&raw[8..12], &[10, 20, 30, 255]);

        encode_raw_rgba(&img, 4, &mut raw).unwrap();
        assert_eq!(u32::from_le_bytes(raw[0..4].try_into().unwrap()), 4);
        assert_eq!(u32::from_le_bytes(raw[4..8].try_into().unwrap()), 2);
        assert_eq!(raw.len(), 8 + 4 * 2 * 4);

        // Directory path fails closed before spawning daemon.
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(Some(dir.path())).unwrap();
        assert!(PreviewDaemon::spawn(&paths, dir.path()).is_err());
    }
}
