use crate::{Paths, Result, fail};
use std::ffi::{CStr, c_char, c_void};

pub(crate) fn tesseract(paths: &Paths) -> Result<String> {
    let library = paths.library(crate::runtimes::TESSERACT_LIBRARY)?;
    // SAFETY: TessVersion has this exact signature in the pinned 5.5.5 C API;
    // its borrowed static string is read while the library owner remains alive.
    let version = unsafe {
        let get = library
            .get::<unsafe extern "C" fn() -> *const c_char>(b"TessVersion\0")
            .map_err(|e| fail(e.to_string()))?;
        version_text(get())?
    };
    reviewed_tesseract_version(version)
}

fn reviewed_tesseract_version(version: String) -> Result<String> {
    if version != "5.5.5" {
        return Err(fail("Tesseract runtime must match packaged version 5.5.5"));
    }
    Ok(version)
}

#[repr(C)]
struct OrtApiBase {
    get_api: unsafe extern "system" fn(u32) -> *const c_void,
    get_version: unsafe extern "system" fn() -> *const c_char,
}

pub(crate) fn onnx(paths: &Paths) -> Result<String> {
    let library = paths.library(crate::runtimes::ONNX_LIBRARY)?;
    // SAFETY: API31's official C header specifies these two function pointers.
    // No inference session/provider is created, and all borrows end before unload.
    let version = unsafe {
        let get = library
            .get::<unsafe extern "system" fn() -> *const OrtApiBase>(b"OrtGetApiBase\0")
            .map_err(|e| fail(e.to_string()))?;
        let base = get()
            .as_ref()
            .ok_or_else(|| fail("ONNX Runtime API base is null"))?;
        if (base.get_api)(24).is_null() {
            return Err(fail("ONNX Runtime does not provide required API24"));
        }
        version_text((base.get_version)())?
    };
    let allowed = if cfg!(windows) {
        matches!(version.as_str(), "1.24.4" | "1.31.0" | "1.31.1")
    } else {
        matches!(version.as_str(), "1.31.0" | "1.31.1")
    };
    if !allowed {
        return Err(fail(format!(
            "ONNX Runtime {version} does not match a packaged release version"
        )));
    }
    Ok(version)
}

unsafe fn version_text(text: *const c_char) -> Result<String> {
    if text.is_null() {
        return Err(fail("Native runtime returned no version"));
    }
    // SAFETY: the verified native API promises a borrowed NUL-terminated version string.
    let text = unsafe { CStr::from_ptr(text) }
        .to_str()
        .map_err(|_| fail("Native runtime version is not UTF-8"))?;
    if text.is_empty() || text.len() > 128 {
        return Err(fail("Native runtime version exceeds limits"));
    }
    Ok(text.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tesseract_admission_rejects_unpatched_and_unreviewed_runtimes() {
        assert_eq!(reviewed_tesseract_version("5.5.5".into()).unwrap(), "5.5.5");
        for version in ["5.5.4", "5.5.5-dev", "5.5.6", "5.6.0", "", "5.5.5 "] {
            assert!(
                reviewed_tesseract_version(version.into()).is_err(),
                "{version}"
            );
        }
    }
}
