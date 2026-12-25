use std::path::Path;

/// Canonical list of supported video and animated image extensions for dialogs,
/// drag-and-drop scans, streaming MIME negotiation, and CLI bulk discovery.
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "mov", "avi", "webm", "m4v", "ts", "mts", "m2ts", "mpg", "mpeg", "wmv", "flv",
    "f4v", "ogv", "ogg", "3gp", "3g2", "vob", "asf", "divx", "xvid", "mxf", "rm", "rmvb", "nut",
    "y4m", "gif", "apng", "webp",
];

pub const DEFAULT_BULK_EXTENSIONS: &str = "mp4,mkv,mov,avi,webm,m4v,ts,mts,m2ts,mpg,mpeg,wmv,flv,f4v,ogv,ogg,3gp,3g2,vob,asf,divx,xvid,mxf,rm,rmvb,nut,y4m,gif,apng,webp";

pub fn is_supported_media_extension(ext: &str) -> bool {
    let trimmed = ext.trim().trim_start_matches('.');
    VIDEO_EXTENSIONS
        .iter()
        .any(|allowed| trimmed.eq_ignore_ascii_case(allowed))
}

pub fn is_supported_media_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(is_supported_media_extension)
}

pub fn content_type_for_extension(ext: &str) -> &'static str {
    let lower = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match lower.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" | "divx" | "xvid" => "video/x-msvideo",
        "ts" | "mts" | "m2ts" => "video/mp2t",
        "mpeg" | "mpg" | "vob" => "video/mpeg",
        "wmv" => "video/x-ms-wmv",
        "asf" => "video/x-ms-asf",
        "flv" | "f4v" => "video/x-flv",
        "ogv" | "ogg" => "video/ogg",
        "3gp" => "video/3gpp",
        "3g2" => "video/3gpp2",
        "mxf" => "application/mxf",
        "rm" | "rmvb" => "application/vnd.rn-realmedia",
        "gif" => "image/gif",
        "apng" => "image/apng",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

pub fn content_type_for_path(path: &Path) -> &'static str {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map_or("application/octet-stream", content_type_for_extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_expanded_video_and_animated_image_formats() {
        for ext in VIDEO_EXTENSIONS {
            assert!(is_supported_media_extension(ext), "missing {ext}");
            assert!(is_supported_media_extension(&ext.to_ascii_uppercase()));
            assert!(is_supported_media_path(Path::new(&format!("clip.{ext}"))));
        }
        assert!(is_supported_media_path(Path::new("anim.GIF")));
        assert!(is_supported_media_path(Path::new("loop.webp")));
        assert!(is_supported_media_path(Path::new("sticker.apng")));
        assert!(!is_supported_media_path(Path::new("notes.txt")));
        assert!(!is_supported_media_path(Path::new("archive.zip")));
        for (ext, mime) in [
            ("mp4", "video/mp4"),
            ("m4v", "video/mp4"),
            ("webm", "video/webm"),
            ("mov", "video/quicktime"),
            ("mkv", "video/x-matroska"),
            ("avi", "video/x-msvideo"),
            ("divx", "video/x-msvideo"),
            ("xvid", "video/x-msvideo"),
            ("ts", "video/mp2t"),
            ("mts", "video/mp2t"),
            ("m2ts", "video/mp2t"),
            ("mpeg", "video/mpeg"),
            ("mpg", "video/mpeg"),
            ("vob", "video/mpeg"),
            ("wmv", "video/x-ms-wmv"),
            ("asf", "video/x-ms-asf"),
            ("flv", "video/x-flv"),
            ("f4v", "video/x-flv"),
            ("ogv", "video/ogg"),
            ("ogg", "video/ogg"),
            ("3gp", "video/3gpp"),
            ("3g2", "video/3gpp2"),
            ("mxf", "application/mxf"),
            ("rm", "application/vnd.rn-realmedia"),
            ("rmvb", "application/vnd.rn-realmedia"),
            ("gif", "image/gif"),
            ("apng", "image/apng"),
            ("webp", "image/webp"),
            ("GIF", "image/gif"),
            ("bin", "application/octet-stream"),
        ] {
            assert_eq!(
                content_type_for_path(Path::new(&format!("a.{ext}"))),
                mime,
                "mime for {ext}"
            );
        }
        assert_eq!(
            DEFAULT_BULK_EXTENSIONS.split(',').count(),
            VIDEO_EXTENSIONS.len()
        );
    }
}
