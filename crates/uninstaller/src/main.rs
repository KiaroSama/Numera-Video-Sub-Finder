#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
use std::path::Path;

#[cfg(any(windows, test))]
fn is_msi_guid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 38
        && bytes[0] == b'{'
        && bytes[37] == b'}'
        && bytes[1..37].iter().enumerate().all(|(i, byte)| match i {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

#[cfg(any(windows, test))]
fn uninstall_args(product_code: &str, quiet: bool) -> Vec<&str> {
    let mut args = vec!["/x", product_code];
    if quiet {
        args.push("/qb");
    }
    args
}

/// Refuses destructive removal of filesystem roots, system directories, shallow paths, or shell metacharacters.
#[cfg(any(windows, test))]
fn is_safe_install_dir(dir: &Path) -> bool {
    if !dir.is_absolute() {
        return false;
    }
    let components = dir.components().count();
    if components < 3 {
        return false;
    }
    let text = dir.to_string_lossy();
    if text.chars().any(|c| {
        matches!(
            c,
            '"' | '&' | '|' | '<' | '>' | '^' | '%' | '!' | ';' | '\0' | '\r' | '\n'
        )
    }) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    for forbidden in [
        r"\windows",
        r"\system32",
        r"\program files\common files",
        r"\users\public",
    ] {
        if lower.ends_with(forbidden) {
            return false;
        }
    }
    true
}

#[cfg(any(windows, test))]
fn build_standalone_uninstall_cmd(install_dir: &Path) -> String {
    let escaped = install_dir.to_string_lossy().replace('"', "");
    format!("timeout /t 2 /nobreak >nul & rd /s /q \"{escaped}\"")
}

#[cfg(any(windows, test))]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(windows)]
mod windows {
    use super::{
        app_version, build_standalone_uninstall_cmd, is_msi_guid, is_safe_install_dir,
        uninstall_args,
    };
    use std::{
        ffi::OsString,
        fs,
        os::windows::ffi::OsStringExt,
        path::{Path, PathBuf},
        process::Command,
        ptr,
    };

    type HKey = *mut std::ffi::c_void;
    type Wide = *mut u16;
    type Dword = *mut u32;
    const HKLM: HKey = 0x8000_0002_u32 as i32 as isize as HKey;
    const HKCU: HKey = 0x8000_0001_u32 as i32 as isize as HKey;
    const READ: u32 = 0x0001 | 0x0008;
    const WRITE: u32 = 0x0002 | 0x0004 | 0x0010 | 0x0001;
    const REG_SZ: u32 = 1;
    const REG_DWORD: u32 = 4;
    const MB_ICONWARNING: u32 = 0x30;
    const MB_ICONINFO: u32 = 0x40;
    const MB_YESNO: u32 = 0x04;
    const MB_ICONQUESTION: u32 = 0x20;
    const IDYES: i32 = 6;
    const PRODUCT: &str = "Numera Video Sub Finder";
    const PUBLISHER: &str = "KiaroSama";
    const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    const STANDALONE_KEY: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Numera Video Sub Finder";
    const SHARED_ICON: &str = r"C:\ProgramData\ShortcutIcons\Numera Video Sub Finder.ico";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: HKey, path: *const u16, opt: u32, mode: u32, out: *mut HKey) -> i32;
        #[rustfmt::skip]
        fn RegCreateKeyExW(
            key: HKey,
            path: *const u16,
            reserved: u32,
            class: Wide,
            opt: u32,
            mode: u32,
            sec: *mut std::ffi::c_void,
            out: *mut HKey,
            disp: Dword,
        ) -> i32;
        #[rustfmt::skip]
        fn RegSetValueExW(
            key: HKey,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            len: u32,
        ) -> i32;
        fn RegDeleteTreeW(key: HKey, subkey: *const u16) -> i32;
        fn RegDeleteValueW(key: HKey, name: *const u16) -> i32;
        #[rustfmt::skip]
        fn RegEnumKeyExW(
            key: HKey,
            index: u32,
            name: Wide,
            len: Dword,
            reserved: Dword,
            class: Wide,
            class_len: Dword,
            time: *mut std::ffi::c_void,
        ) -> i32;
        #[rustfmt::skip]
        fn RegQueryValueExW(
            key: HKey,
            name: *const u16,
            reserved: Dword,
            kind: Dword,
            data: *mut u8,
            len: Dword,
        ) -> i32;
        fn RegCloseKey(key: HKey) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: HKey, text: *const u16, title: *const u16, flags: u32) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(path: *mut u16, len: u32) -> u32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    struct RegistryKey(HKey);

    impl RegistryKey {
        fn open(parent: HKey, path: &str, mode: u32) -> Option<Self> {
            let mut owned = ptr::null_mut();
            // SAFETY: path is NUL-terminated and out points to writable storage.
            let status = unsafe { RegOpenKeyExW(parent, wide(path).as_ptr(), 0, mode, &mut owned) };
            (status == 0 && !owned.is_null()).then(|| Self(owned))
        }

        fn create(parent: HKey, path: &str) -> Option<Self> {
            let mut owned = ptr::null_mut();
            // SAFETY: path is NUL-terminated and optional pointers are null.
            #[rustfmt::skip]
            let status = unsafe { RegCreateKeyExW(parent, wide(path).as_ptr(), 0, ptr::null_mut(),
                0, WRITE, ptr::null_mut(), &mut owned, ptr::null_mut()) };
            (status == 0 && !owned.is_null()).then(|| Self(owned))
        }

        fn set_sz(&self, name: &str, value: &str) -> bool {
            let buf = wide(value);
            let bytes = (buf.len() * 2) as u32;
            // SAFETY: buf is live, NUL-terminated UTF-16, and bytes equals its byte length.
            unsafe {
                RegSetValueExW(
                    self.0,
                    wide(name).as_ptr(),
                    0,
                    REG_SZ,
                    buf.as_ptr().cast(),
                    bytes,
                ) == 0
            }
        }

        fn set_dword(&self, name: &str, value: u32) -> bool {
            let bytes = value.to_le_bytes();
            // SAFETY: bytes is a valid 4-byte stack array.
            unsafe {
                RegSetValueExW(self.0, wide(name).as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4) == 0
            }
        }

        fn is_product(&self) -> bool {
            let mut data = [0_u16; 128];
            let mut bytes = std::mem::size_of_val(&data) as u32;
            let mut kind = 0;
            // SAFETY: buffers are writable with exact byte sizes.
            #[rustfmt::skip]
            let status = unsafe { RegQueryValueExW(self.0, wide("DisplayName").as_ptr(),
                ptr::null_mut(), &mut kind, data.as_mut_ptr().cast(), &mut bytes) };
            status == 0
                && kind == REG_SZ
                && bytes.is_multiple_of(2)
                && data.get(..(bytes / 2) as usize) == Some(wide(PRODUCT).as_slice())
        }
    }

    impl Drop for RegistryKey {
        fn drop(&mut self) {
            // SAFETY: RegistryKey owns one opened handle.
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn find_msi_product(parent: HKey, uninstall: &str) -> Option<String> {
        let root = RegistryKey::open(parent, uninstall, READ)?;
        let mut name = [0_u16; 256];
        for index in 0..u32::MAX {
            let mut len = name.len() as u32;
            // SAFETY: name and len are valid writable buffers.
            #[rustfmt::skip]
            let status = unsafe { RegEnumKeyExW(root.0, index, name.as_mut_ptr(), &mut len,
                ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) };
            if status != 0 {
                break;
            }
            if let Some(code) = name
                .get(..len as usize)
                .and_then(|value| String::from_utf16(value).ok())
                && is_msi_guid(&code)
                && RegistryKey::open(root.0, &code, READ).is_some_and(|key| key.is_product())
            {
                return Some(code);
            }
        }
        None
    }

    fn system_directory() -> std::io::Result<PathBuf> {
        let mut path = [0_u16; 260];
        // SAFETY: path buffer holds 260 UTF-16 code units.
        let len = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
        if len == 0 || len >= path.len() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(PathBuf::from(OsString::from_wide(&path[..len])))
    }

    fn message(text: &str, flags: u32) -> i32 {
        let (msg, title) = (wide(text), wide(PRODUCT));
        // SAFETY: both strings are live NUL-terminated UTF-16 buffers.
        unsafe { MessageBoxW(ptr::null_mut(), msg.as_ptr(), title.as_ptr(), flags) }
    }

    fn remove_leftover_shortcuts() {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let desktop = PathBuf::from(&profile)
                .join("Desktop")
                .join(format!("{PRODUCT}.lnk"));
            let _ = fs::remove_file(desktop);
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let start = PathBuf::from(&appdata)
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(format!("{PRODUCT}.lnk"));
            let _ = fs::remove_file(start);
        }
        let _ = fs::remove_file(SHARED_ICON);
    }

    fn remove_gpu_preferences(dir: &Path) {
        const KEY_READ_WRITE: u32 = 0x20019 | 0x0002;
        const GPU_PREFS_KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
        const PREF_VALUE: &str = "GpuPreference=2;";
        let mut handle: HKey = ptr::null_mut();
        // SAFETY: subkey is NUL-terminated UTF-16; handle is closed below.
        unsafe {
            if RegOpenKeyExW(
                HKCU,
                wide(GPU_PREFS_KEY).as_ptr(),
                0,
                KEY_READ_WRITE,
                &mut handle,
            ) != 0
            {
                return;
            }
            for exe_name in [
                "Numera Video Sub Finder.exe",
                "Numera-Video-Sub-Finder-cli.exe",
            ] {
                let path = dir.join(exe_name);
                let val_name = path.to_string_lossy();
                let val_name = val_name.strip_prefix(r"\\?\").unwrap_or(&val_name);
                let vn = wide(val_name);
                let mut kind: u32 = 0;
                let mut size: u32 = 0;
                if RegQueryValueExW(
                    handle,
                    vn.as_ptr(),
                    ptr::null_mut(),
                    &mut kind,
                    ptr::null_mut(),
                    &mut size,
                ) == 0
                    && kind == 1
                    && size > 0
                    && size <= 256
                {
                    let mut buf = vec![0u8; size as usize];
                    if RegQueryValueExW(
                        handle,
                        vn.as_ptr(),
                        ptr::null_mut(),
                        &mut kind,
                        buf.as_mut_ptr(),
                        &mut size,
                    ) == 0
                    {
                        let units: Vec<u16> = buf[..(size as usize)]
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                        if String::from_utf16_lossy(&units[..end]) == PREF_VALUE {
                            let _ = RegDeleteValueW(handle, vn.as_ptr());
                        }
                    }
                }
            }
            RegCloseKey(handle);
        }
    }

    fn unregister_standalone() {
        // SAFETY: subkey is NUL-terminated UTF-16.
        unsafe {
            let _ = RegDeleteTreeW(HKCU, wide(STANDALONE_KEY).as_ptr());
        }
    }

    fn register_standalone(exe: &Path, dir: &Path) -> bool {
        let Some(key) = RegistryKey::create(HKCU, STANDALONE_KEY) else {
            return false;
        };
        let uninstall = format!("\"{}\"", exe.display());
        let quiet = format!("\"{}\" --quiet", exe.display());
        let icon = format!("{},0", exe.display());
        let size_kb = fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len() / 1024)
            .sum::<u64>()
            .min(u32::MAX as u64) as u32;
        key.set_sz("DisplayName", PRODUCT)
            && key.set_sz("DisplayVersion", app_version())
            && key.set_sz("Publisher", PUBLISHER)
            && key.set_sz("DisplayIcon", &icon)
            && key.set_sz("InstallLocation", &dir.to_string_lossy())
            && key.set_sz("UninstallString", &uninstall)
            && key.set_sz("QuietUninstallString", &quiet)
            && key.set_dword("NoModify", 1)
            && key.set_dword("NoRepair", 1)
            && key.set_dword("EstimatedSize", size_kb)
    }

    fn is_valid_app_dir(dir: &Path) -> bool {
        is_safe_install_dir(dir)
            && (dir.join("numera-video-sub-finder.exe").is_file()
                || dir.join("Numera Video Sub Finder.exe").is_file())
    }

    pub(super) fn run() -> std::process::ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let quiet = args.iter().any(|arg| arg == "--quiet");
        let Ok(exe) = std::env::current_exe() else {
            return std::process::ExitCode::FAILURE;
        };
        let Some(install_dir) = exe.parent() else {
            return std::process::ExitCode::FAILURE;
        };

        if args.iter().any(|arg| arg == "--register") {
            if !is_valid_app_dir(install_dir) {
                return std::process::ExitCode::FAILURE;
            }
            return if register_standalone(&exe, install_dir) {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            };
        }
        if args.iter().any(|arg| arg == "--unregister") {
            unregister_standalone();
            return std::process::ExitCode::SUCCESS;
        }

        // Mode 1: MSI installed — invoke Windows Installer cleanly and remove stale icon/shortcuts.
        let msi_product = [(HKLM, UNINSTALL), (HKLM, UNINSTALL_32), (HKCU, UNINSTALL)]
            .into_iter()
            .find_map(|(root, path)| find_msi_product(root, path));
        if let Some(product) = msi_product {
            let started = system_directory().and_then(|directory| {
                Command::new(directory.join("msiexec.exe"))
                    .current_dir(directory)
                    .args(uninstall_args(&product, quiet))
                    .status()
            });
            match started {
                Ok(status) if status.success() => {
                    unregister_standalone();
                    remove_gpu_preferences(install_dir);
                    remove_leftover_shortcuts();
                    return std::process::ExitCode::SUCCESS;
                }
                Ok(_) => return std::process::ExitCode::FAILURE,
                Err(_) => {
                    message(
                        "Could not start Windows Installer. Open Control Panel -> Programs and Features to uninstall Numera Video Sub Finder.",
                        MB_ICONWARNING,
                    );
                    return std::process::ExitCode::FAILURE;
                }
            }
        }

        // Mode 2: Standalone / portable install folder — complete removal with confirmation.
        if !is_valid_app_dir(install_dir) {
            message(
                "Numera Video Sub Finder does not appear to be installed in this folder.",
                MB_ICONWARNING,
            );
            return std::process::ExitCode::FAILURE;
        }
        if !quiet {
            let answer = message(
                "Remove Numera Video Sub Finder, its shortcuts, and Control Panel entry from this computer?",
                MB_YESNO | MB_ICONQUESTION,
            );
            if answer != IDYES {
                return std::process::ExitCode::SUCCESS;
            }
        }
        unregister_standalone();
        remove_gpu_preferences(install_dir);
        remove_leftover_shortcuts();
        let cmd = build_standalone_uninstall_cmd(install_dir);
        if let Ok(sys) = system_directory() {
            let _ = Command::new(sys.join("cmd.exe")).args(["/C", &cmd]).spawn();
        }
        if !quiet {
            message(
                "Numera Video Sub Finder is being removed completely.",
                MB_ICONINFO,
            );
        }
        std::process::ExitCode::SUCCESS
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::run()
}

#[cfg(not(windows))]
fn main() {
    println!("Numera Video Sub Finder uninstaller (Windows)");
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "{7E5B4C21-9a3d-4F82-B10E-6C2A8D4E9F15}";

    #[test]
    fn accepts_only_braced_msi_product_guids() {
        assert!(is_msi_guid(GUID));
        for invalid in [
            GUID.trim_matches(['{', '}']),
            "{7E5B4C21-9a3d-4F82-B10E-6C2A8D4E9F1}",
            "{7E5B4C21_9a3d-4F82-B10E-6C2A8D4E9F15}",
            "{7E5B4C21-9a3d-4F82-B10E-6C2A8D4E9F1G}",
            "{7E5B4C21-9a3d-4F82-B10E-6C2A8D4E9F1é}",
            "",
        ] {
            assert!(!is_msi_guid(invalid), "accepted {invalid:?}");
        }
    }

    #[test]
    fn requests_basic_ui_only_in_quiet_mode() {
        assert_eq!(uninstall_args(GUID, false), ["/x", GUID]);
        assert_eq!(uninstall_args(GUID, true), ["/x", GUID, "/qb"]);
    }

    #[test]
    fn rejects_unsafe_or_shallow_install_dirs_and_formats_cleanup_cmd() {
        assert!(!is_safe_install_dir(Path::new("relative/dir")));
        #[cfg(windows)]
        {
            assert!(!is_safe_install_dir(Path::new(r"C:\")));
            assert!(!is_safe_install_dir(Path::new(r"C:\Windows")));
            assert!(!is_safe_install_dir(Path::new(r"C:\Windows\System32")));
            assert!(!is_safe_install_dir(Path::new(r"C:\Apps\NVSF & calc")));
            assert!(!is_safe_install_dir(Path::new(r"C:\Apps\NVSF|whoami")));
            assert!(!is_safe_install_dir(Path::new(r"C:\Apps\NVSF;dir")));
            assert!(!is_safe_install_dir(Path::new(r"C:\Apps\NVSF%PATH%")));
            assert!(!is_safe_install_dir(Path::new("C:\\Apps\\NVSF\"bad")));
            assert!(is_safe_install_dir(Path::new(
                r"C:\Program Files\Numera Video Sub Finder"
            )));
        }
        let cmd = build_standalone_uninstall_cmd(Path::new(r"C:\Apps\NVSF"));
        assert!(cmd.contains("rd /s /q"));
        assert!(!app_version().is_empty());
    }
}
