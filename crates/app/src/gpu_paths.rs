//! Automatic runtime discovery for host GPU / CUDA 13 / cuDNN 9 libraries.
//!
//! Already-running shells and GUI apps do not inherit newly installed NVIDIA
//! toolkit paths until restarted. On Windows this module reads both live
//! environment variables and the Windows Registry (`HKLM` / `HKCU`) plus
//! standard NVIDIA install roots, registers qualifying directories with
//! `AddDllDirectory`, and prepends them to the process `PATH` so ONNX Runtime
//! and child worker processes locate `cudnn64_9.dll` and `cublas64_*.dll`
//! automatically with zero manual configuration.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DISCOVERED: OnceLock<Vec<PathBuf>> = OnceLock::new();

#[cfg(windows)]
const MARKER_DLLS: &[&str] = &[
    "cudnn64_9.dll",
    "cublas64_13.dll",
    "cublas64_12.dll",
    "cudart64_13.dll",
    "cudart64_12.dll",
    "DirectML.dll",
];

/// Ensure host GPU DLL directories are discovered and registered once.
pub fn init() -> &'static [PathBuf] {
    DISCOVERED.get_or_init(discover_and_register)
}

/// Return the deduplicated list of auto-discovered host GPU runtime directories.
pub fn discovered_gpu_dirs() -> &'static [PathBuf] {
    init()
}

#[cfg(not(windows))]
fn discover_and_register() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for key in ["CUDA_PATH", "CUDNN_PATH", "LD_LIBRARY_PATH"] {
        if let Some(val) = std::env::var_os(key) {
            for p in std::env::split_paths(&val) {
                if p.is_absolute()
                    && !p
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
                    && p.is_dir()
                    && !dirs.contains(&p)
                    && has_linux_gpu_lib(&p)
                {
                    dirs.push(p);
                }
            }
        }
    }
    for std_dir in [
        "/usr/local/cuda/lib64",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
    ] {
        let p = PathBuf::from(std_dir);
        if p.is_dir() && !dirs.contains(&p) && has_linux_gpu_lib(&p) {
            dirs.push(p);
        }
    }
    dirs
}

#[cfg(not(windows))]
fn has_linux_gpu_lib(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.filter_map(Result::ok).any(|e| {
        let name = e.file_name();
        let s = name.to_string_lossy();
        s.starts_with("libcudnn") || s.starts_with("libcublas") || s.starts_with("libcudart")
    })
}

#[cfg(windows)]
fn has_windows_gpu_dll(dir: &Path) -> bool {
    MARKER_DLLS.iter().any(|name| dir.join(name).is_file())
}

#[cfg(windows)]
fn push_if_gpu_dir(out: &mut Vec<PathBuf>, dir: PathBuf) {
    if !dir.is_dir() || out.contains(&dir) {
        return;
    }
    if has_windows_gpu_dll(&dir) {
        out.push(dir);
    }
}

#[cfg(windows)]
fn push_cudnn_subdirs(out: &mut Vec<PathBuf>, base: &Path) {
    if !base.is_dir() {
        return;
    }
    push_if_gpu_dir(out, base.to_path_buf());
    let bin = base.join("bin");
    push_if_gpu_dir(out, bin.clone());
    push_if_gpu_dir(out, bin.join("x64"));
    // cuDNN 9.x layout: <CUDNN_PATH>\bin\<cuda_ver>\x64 (e.g. bin\13.5\x64).
    let mut cuda_subdirs = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&bin) {
        for entry in entries.filter_map(Result::ok) {
            let p = entry.path();
            if p.is_dir() {
                cuda_subdirs.push(p);
            }
        }
    }
    // Prefer newest CUDA version first (e.g., 13.5 over 12.9).
    cuda_subdirs.sort();
    cuda_subdirs.reverse();
    for sub in cuda_subdirs {
        push_if_gpu_dir(out, sub.join("x64"));
        push_if_gpu_dir(out, sub);
    }
}

#[cfg(windows)]
fn push_cuda_subdirs(out: &mut Vec<PathBuf>, base: &Path) {
    if !base.is_dir() {
        return;
    }
    let bin = base.join("bin");
    push_if_gpu_dir(out, bin.join("x64"));
    push_if_gpu_dir(out, bin);
}

#[cfg(windows)]
fn scan_nvidia_root(out: &mut Vec<PathBuf>, root: &Path) {
    if !root.is_dir() {
        return;
    }
    // Match CUDA toolkits (e.g., NVIDIA GPU Computing Toolkit\CUDA\v13.5.1)
    let cuda_roots = [
        root.join("NVIDIA GPU Computing Toolkit").join("CUDA"),
        root.join("NVIDIA")
            .join("NVIDIA GPU Computing Toolkit")
            .join("CUDA"),
    ];
    for cuda_root in cuda_roots {
        if let Ok(entries) = std::fs::read_dir(&cuda_root) {
            let mut versions: Vec<_> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            versions.sort();
            versions.reverse();
            for v in versions {
                push_cuda_subdirs(out, &v);
            }
        }
    }
    // Match cuDNN installs (e.g., NVIDIA\CUDNN\v9.29)
    let cudnn_root = root.join("NVIDIA").join("CUDNN");
    if let Ok(entries) = std::fs::read_dir(&cudnn_root) {
        let mut versions: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for v in versions {
            push_cudnn_subdirs(out, &v);
        }
    }
}

#[cfg(windows)]
fn read_registry_env_string(hkey: isize, subkey: &str, value_name: &str) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hkey: isize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: isize,
            lp_value_name: *const u16,
            lp_reserved: *mut u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }
    const KEY_READ: u32 = 0x20019;
    let to_wide = |s: &str| -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let mut handle: isize = 0;
    let sk = to_wide(subkey);
    let vn = to_wide(value_name);
    // SAFETY: valid null-terminated UTF-16 pointers, handle closed before return.
    unsafe {
        if RegOpenKeyExW(hkey, sk.as_ptr(), 0, KEY_READ, &mut handle) != 0 {
            return None;
        }
        let mut size: u32 = 0;
        let mut kind: u32 = 0;
        let rc = RegQueryValueExW(
            handle,
            vn.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        );
        if rc != 0 || size == 0 || size > 131_072 {
            RegCloseKey(handle);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = RegQueryValueExW(
            handle,
            vn.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            buf.as_mut_ptr(),
            &mut size,
        );
        RegCloseKey(handle);
        if rc != 0 || (kind != 1 && kind != 2) {
            return None;
        }
        let u16_slice: Vec<u16> = buf[..(size as usize)]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let trimmed = u16_slice
            .iter()
            .position(|&c| c == 0)
            .map_or(&u16_slice[..], |i| &u16_slice[..i]);
        Some(String::from_utf16_lossy(trimmed))
    }
}

#[cfg(windows)]
fn register_dll_dirs(dirs: &[PathBuf]) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
        fn AddDllDirectory(new_directory: *const u16) -> *mut core::ffi::c_void;
    }
    const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x0000_1000;
    const LOAD_LIBRARY_SEARCH_USER_DIRS: u32 = 0x0000_0400;
    if dirs.is_empty() {
        return;
    }
    // SAFETY: safe Win32 DLL directory search API with null-terminated UTF-16 paths.
    unsafe {
        let _ = SetDefaultDllDirectories(
            LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS,
        );
        for dir in dirs {
            let wide: Vec<u16> = OsStr::new(dir)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let _ = AddDllDirectory(wide.as_ptr());
        }
    }
    // Also prepend discovered dirs to process PATH so child worker processes inherit them.
    let existing = std::env::var_os("PATH").unwrap_or_default();
    let mut combined: Vec<PathBuf> = dirs.to_vec();
    for p in std::env::split_paths(&existing) {
        if !combined.contains(&p) {
            combined.push(p);
        }
    }
    if let Ok(joined) = std::env::join_paths(combined) {
        // SAFETY: called once during single-threaded startup / OnceLock initialization before spawning workers.
        unsafe {
            std::env::set_var("PATH", joined);
        }
    }
}

#[cfg(windows)]
fn discover_and_register() -> Vec<PathBuf> {
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as isize;
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as isize;
    const HKLM_ENV: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
    const HKCU_ENV: &str = r"Environment";

    let mut dirs = Vec::new();
    // 1. Live process env vars.
    if let Some(p) = std::env::var_os("CUDNN_PATH") {
        push_cudnn_subdirs(&mut dirs, Path::new(&p));
    }
    if let Some(p) = std::env::var_os("CUDA_PATH") {
        push_cuda_subdirs(&mut dirs, Path::new(&p));
    }
    for (k, v) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("CUDA_PATH_V") {
            push_cuda_subdirs(&mut dirs, Path::new(&v));
        }
    }
    if let Some(path_val) = std::env::var_os("PATH") {
        for p in std::env::split_paths(&path_val) {
            push_if_gpu_dir(&mut dirs, p);
        }
    }
    // 2. Live Windows Registry environment (finds installs added after shell launch).
    for (hive, subkey) in [
        (HKEY_LOCAL_MACHINE, HKLM_ENV),
        (HKEY_CURRENT_USER, HKCU_ENV),
    ] {
        if let Some(val) = read_registry_env_string(hive, subkey, "CUDNN_PATH") {
            push_cudnn_subdirs(&mut dirs, Path::new(&val));
        }
        if let Some(val) = read_registry_env_string(hive, subkey, "CUDA_PATH") {
            push_cuda_subdirs(&mut dirs, Path::new(&val));
        }
        if let Some(val) = read_registry_env_string(hive, subkey, "Path") {
            for p in std::env::split_paths(&val) {
                push_if_gpu_dir(&mut dirs, p);
            }
        }
    }
    // 3. Standard NVIDIA install roots across common drives.
    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        let root = PathBuf::from(format!(r"{drive}:\Program Files"));
        scan_nvidia_root(&mut dirs, &root);
    }
    register_dll_dirs(&dirs);
    dirs
}
