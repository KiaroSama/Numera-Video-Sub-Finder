use crate::state::Host;
#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(windows)]
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};
use tauri::http::{Method, Request, Response, StatusCode, header, response::Builder};

const CHUNK_LIMIT: u64 = 4 * 1024 * 1024;

pub(crate) fn handle(host: &Host, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    stream(host, &request).unwrap_or_else(|_| unavailable(StatusCode::INTERNAL_SERVER_ERROR))
}

fn stream(host: &Host, request: &Request<Vec<u8>>) -> io::Result<Response<Vec<u8>>> {
    let head = request.method() == Method::HEAD;
    if !head && request.method() != Method::GET {
        return finish(
            response(StatusCode::METHOD_NOT_ALLOWED)
                .header(header::ALLOW, "GET, HEAD")
                .header(header::CACHE_CONTROL, "no-store"),
            Vec::new(),
        );
    }
    let source =
        decode_token(request.uri().path()).and_then(|token| host.source_path_for_token(&token));
    let Some((mut file, total, mime)) = source.as_deref().and_then(open_source) else {
        return Ok(unavailable(StatusCode::NOT_FOUND));
    };
    let builder = response(StatusCode::OK).header(header::CONTENT_TYPE, mime);
    if head {
        return finish(
            builder
                .header(header::CACHE_CONTROL, "private, max-age=300")
                .header(header::CONTENT_LENGTH, total),
            Vec::new(),
        );
    }
    let all = request.headers().get_all(header::RANGE);
    let mut headers = all.iter();
    let range = match headers.next() {
        Some(value) if headers.next().is_none() => value
            .to_str()
            .ok()
            .and_then(|value| parse_byte_range(value, total)),
        Some(_) => None,
        // This transport owns a bounded body, so it cannot fulfill a large full GET.
        // An explicit error lets the player use its native decoder instead of truncated media.
        None if total > CHUNK_LIMIT => return Ok(unavailable(StatusCode::NOT_IMPLEMENTED)),
        None => None,
    };
    let (builder, length) = if let Some((start, end)) = range {
        let value = format!("bytes {start}-{end}/{total}");
        let partial = builder
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, value);
        file.seek(SeekFrom::Start(start))?;
        (partial, end - start + 1)
    } else if request.headers().contains_key(header::RANGE) {
        return finish(
            builder
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CACHE_CONTROL, "no-store")
                .header(header::CONTENT_RANGE, format!("bytes */{total}")),
            Vec::new(),
        );
    } else {
        (builder, total)
    };
    let mut body = vec![0; length as usize];
    file.read_exact(&mut body)?;
    finish(
        builder
            .header(header::CACHE_CONTROL, "private, max-age=300")
            .header(header::CONTENT_LENGTH, length),
        body,
    )
}

fn finish(builder: Builder, body: Vec<u8>) -> io::Result<Response<Vec<u8>>> {
    builder.body(body).map_err(io::Error::other)
}

fn response(status: StatusCode) -> Builder {
    Response::builder()
        .status(status)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
}

pub(crate) fn unavailable(status: StatusCode) -> Response<Vec<u8>> {
    response(status)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn open_source(path: &Path) -> Option<(File, u64, &'static str)> {
    if !std::fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "linux")]
    options.custom_flags(
        0x800
            | if cfg!(target_arch = "aarch64") {
                0x8000
            } else {
                0x20000
            },
    ); // O_NONBLOCK | O_NOFOLLOW
    #[cfg(windows)]
    options.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    let file = options.open(path).ok()?;
    let metadata = file.metadata().ok()?;
    #[cfg(windows)]
    if metadata.file_attributes() & 0x400 != 0 {
        return None; // FILE_ATTRIBUTE_REPARSE_POINT
    }
    metadata
        .is_file()
        .then(|| (file, metadata.len(), content_type(path)))
}

fn decode_token(path: &str) -> Option<String> {
    let mut input = path.strip_prefix('/')?.bytes();
    let mut decoded = Vec::with_capacity(input.len());
    let hex = |byte| char::from(byte).to_digit(16).map(|digit| digit as u8);
    while let Some(byte) = input.next() {
        decoded.push(if byte == b'%' {
            (hex(input.next()?)? << 4) | hex(input.next()?)?
        } else {
            byte
        });
    }
    let token = String::from_utf8(decoded).ok()?;
    (!matches!(token.as_str(), "" | "." | "..") && !token.contains(['/', '\\', '\0']))
        .then_some(token)
}

fn parse_byte_range(header: &str, total: u64) -> Option<(u64, u64)> {
    let (unit, bounds) = header.trim().split_once('=')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let last = total.checked_sub(1)?;
    let (start, end) = bounds.split_once('-')?;
    if start.is_empty() {
        let length = decimal(end)?.min(CHUNK_LIMIT);
        return (length > 0).then(|| (total.saturating_sub(length), last));
    }
    let start = decimal(start)?;
    let end = if end.is_empty() {
        last
    } else {
        decimal(end)?.min(last)
    };
    (start <= end).then(|| (start, end.min(start.saturating_add(CHUNK_LIMIT - 1))))
}

fn decimal(digits: &str) -> Option<u64> {
    if digits.is_empty() {
        return None;
    }
    digits.bytes().try_fold(0u64, |value, byte| {
        let digit = char::from(byte).to_digit(10)?;
        Some(value.saturating_mul(10).saturating_add(u64::from(digit)))
    })
}

fn content_type(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("mp4" | "m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("ts") => "video/mp2t",
        Some("mpeg" | "mpg") => "video/mpeg",
        Some("wmv") => "video/x-ms-wmv",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_caps_single_ranges() {
        let total = CHUNK_LIMIT * 5;
        for (header, expected) in [
            ("bytes=10-19", (10, 19)),
            ("bytes=0-", (0, CHUNK_LIMIT - 1)),
            ("bytes=1-999999999", (1, CHUNK_LIMIT)),
            ("bytes=-512", (total - 512, total - 1)),
            ("Bytes=-9999999999", (total - CHUNK_LIMIT, total - 1)),
        ] {
            assert_eq!(parse_byte_range(header, total), Some(expected), "{header}");
        }
        for header in "items=0-4 bytes= bytes=- bytes=-0 bytes=1 bytes=+1-2 bytes=1-0 bytes=10- bytes=9999999999999999999999- bytes=0-1,4-6".split_whitespace() {
            assert_eq!(parse_byte_range(header, 10), None, "{header}");
        }
        assert_eq!(parse_byte_range("bytes=0-", 0), None);
    }

    #[test]
    fn accepts_only_a_single_utf8_token() {
        assert_eq!(decode_token("/caf%C3%A9").as_deref(), Some("café"));
        for path in "/ /%FF /% /a/b //a /a%2Fb /a%5Cb /%2e%2e".split_whitespace() {
            assert!(decode_token(path).is_none(), "{path}");
        }
    }

    #[test]
    fn maps_media_types_case_insensitively() {
        let names = "one.MP4 one.m4v one.webm one.mov one.mkv one.avi one.ts one.mpg one.mpeg one.wmv unknown";
        let types = "video/mp4 video/mp4 video/webm video/quicktime video/x-matroska video/x-msvideo video/mp2t video/mpeg video/mpeg video/x-ms-wmv application/octet-stream";
        for (name, mime) in names.split_whitespace().zip(types.split_whitespace()) {
            assert_eq!(content_type(Path::new(name)), mime);
        }
    }

    #[test]
    fn serves_a_granted_file_with_bounded_bodies() {
        let root = tempfile::tempdir().unwrap();
        let paths = nvsf_app::Paths::new(Some(root.path())).unwrap();
        let log = nvsf_app::logging::Log::new(&paths, "media-stream-test");
        let host = Host::new(paths, log);
        let path = root.path().join("video.mp4");
        std::fs::write(&path, b"1234567890").unwrap();
        let mut grants = host.0.sources.lock().unwrap();
        grants.insert("granted".into(), path.clone());
        drop(grants);
        let request = |method, uri: &str, range: &str| {
            let mut req = Request::builder().method(method).uri(uri);
            if !range.is_empty() {
                req = req.header(header::RANGE, range);
            }
            handle(&host, req.body(Vec::new()).unwrap())
        };
        let partial = request(Method::GET, "/granted", "bytes=2-4");
        assert_eq!(partial.status(), 206);
        assert_eq!(partial.headers()[header::CONTENT_RANGE], "bytes 2-4/10");
        assert_eq!(partial.headers()[header::CONTENT_LENGTH], "3");
        assert_eq!(
            partial.headers()[header::CACHE_CONTROL],
            "private, max-age=300"
        );
        assert_eq!(
            partial
                .headers()
                .get_all(header::CACHE_CONTROL)
                .iter()
                .count(),
            1
        );
        assert_eq!(partial.body().as_slice(), b"345");
        let invalid = request(Method::GET, "/granted", "bytes=10-");
        assert_eq!(invalid.status(), 416);
        assert_eq!(invalid.headers()[header::CONTENT_RANGE], "bytes */10");
        assert_eq!(invalid.headers()[header::CACHE_CONTROL], "no-store");
        let missing = request(Method::GET, "/unknown", "");
        assert_eq!(missing.status(), 404);
        assert_eq!(missing.headers()[header::CACHE_CONTROL], "no-store");
        let full = request(Method::GET, "/granted", "");
        assert_eq!(full.status(), 200);
        assert_eq!(full.body().as_slice(), b"1234567890");
        let head = request(Method::HEAD, "/granted", "bytes=2-4");
        assert_eq!(head.headers()[header::CONTENT_LENGTH], "10");
        assert!(head.body().is_empty());
        let mut bytes = vec![0; CHUNK_LIMIT as usize + 1];
        bytes[CHUNK_LIMIT as usize] = 0xa5;
        std::fs::write(&path, &bytes).unwrap();
        let large = request(Method::GET, "/granted", "");
        assert_eq!(large.status(), StatusCode::NOT_IMPLEMENTED);
        assert!(large.body().is_empty());
        assert!(!large.headers().contains_key(header::CONTENT_RANGE));
        assert_eq!(large.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(large.headers()[header::ACCEPT_RANGES], "bytes");
        let first = request(Method::GET, "/granted", "bytes=0-");
        assert_eq!(first.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(first.body().len(), CHUNK_LIMIT as usize);
        assert_eq!(first.body().as_slice(), &bytes[..CHUNK_LIMIT as usize]);
        let last = request(Method::GET, "/granted", "bytes=-1");
        assert_eq!(last.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(last.body().as_slice(), &[0xa5]);
        assert_eq!(
            last.headers()[header::CONTENT_RANGE],
            format!("bytes {CHUNK_LIMIT}-{CHUNK_LIMIT}/{}", CHUNK_LIMIT + 1)
        );
        let head = request(Method::HEAD, "/granted", "");
        assert_eq!(head.status(), StatusCode::OK);
        assert_eq!(
            head.headers()[header::CONTENT_LENGTH],
            bytes.len().to_string()
        );
        assert!(head.body().is_empty());
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}
