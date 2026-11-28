#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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

#[cfg(windows)]
mod windows {
    use super::{is_msi_guid, uninstall_args};
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, process::Command, ptr};

    type HKey = *mut std::ffi::c_void;
    type Wide = *mut u16;
    type Dword = *mut u32;
    const HKLM: HKey = 0x8000_0002_u32 as i32 as isize as HKey;
    const HKCU: HKey = 0x8000_0001_u32 as i32 as isize as HKey;
    const READ: u32 = 0x0001 | 0x0008;
    const REG_SZ: u32 = 1;
    const PRODUCT: &str = "Numera Video Sub Finder";
    const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: HKey, path: *const u16, opt: u32, mode: u32, out: *mut HKey) -> i32;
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
        fn open(parent: HKey, path: &str) -> Option<Self> {
            let mut owned = ptr::null_mut();
            // SAFETY: the path is NUL-terminated and the output points to writable storage.
            let status = unsafe { RegOpenKeyExW(parent, wide(path).as_ptr(), 0, READ, &mut owned) };
            (status == 0 && !owned.is_null()).then(|| Self(owned))
        }

        fn is_product(&self) -> bool {
            let mut data = [0_u16; 128];
            let mut bytes = std::mem::size_of_val(&data) as u32;
            let mut kind = 0;
            // SAFETY: the buffer has the stated capacity and every output is writable.
            #[rustfmt::skip]
            let status = unsafe { RegQueryValueExW(self.0, wide("DisplayName").as_ptr(),
                ptr::null_mut(), &mut kind, data.as_mut_ptr().cast(), &mut bytes) };
            status == 0
                && kind == REG_SZ
                && bytes % 2 == 0
                && data.get(..(bytes / 2) as usize) == Some(wide(PRODUCT).as_slice())
        }
    }

    impl Drop for RegistryKey {
        fn drop(&mut self) {
            // SAFETY: a RegistryKey owns one successfully opened handle.
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn find_product(parent: HKey, uninstall: &str) -> Option<String> {
        let root = RegistryKey::open(parent, uninstall)?;
        let mut name = [0_u16; 256];
        for index in 0..u32::MAX {
            let mut len = name.len() as u32;
            // SAFETY: name and len are valid writable buffers; optional parameters are null.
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
                && RegistryKey::open(root.0, &code).is_some_and(|key| key.is_product())
            {
                return Some(code);
            }
        }
        None
    }

    fn system_directory() -> std::io::Result<PathBuf> {
        let mut path = [0_u16; 260];
        // SAFETY: the buffer has space for the stated number of UTF-16 units.
        let len = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
        if len == 0 || len >= path.len() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(PathBuf::from(OsString::from_wide(&path[..len])))
    }

    fn show_error(message: &str) {
        // SAFETY: both strings are NUL-terminated and remain live throughout the call.
        let (message, title) = (wide(message), wide(PRODUCT));
        unsafe { MessageBoxW(ptr::null_mut(), message.as_ptr(), title.as_ptr(), 0x30) };
    }

    pub(super) fn run() -> std::process::ExitCode {
        let product = [(HKLM, UNINSTALL), (HKLM, UNINSTALL_32), (HKCU, UNINSTALL)]
            .into_iter()
            .find_map(|(root, path)| find_product(root, path));
        if let Some(product) = product {
            let quiet = std::env::args_os().skip(1).any(|arg| arg == "--quiet");
            if system_directory()
                .and_then(|directory| {
                    Command::new(directory.join("msiexec.exe"))
                        .current_dir(directory)
                        .args(uninstall_args(&product, quiet))
                        .spawn()
                })
                .is_ok()
            {
                return std::process::ExitCode::SUCCESS;
            }
            show_error(
                "Could not start Windows Installer. Use Installed Apps to uninstall Numera Video Sub Finder.",
            );
        } else {
            show_error(
                "Numera Video Sub Finder does not appear to be installed via Windows Installer (MSI).",
            );
        }
        std::process::ExitCode::FAILURE
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::run()
}

#[cfg(not(windows))]
fn main() {
    println!("Windows MSI uninstaller");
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
}
