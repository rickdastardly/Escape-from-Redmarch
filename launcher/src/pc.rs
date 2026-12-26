//! What each kind of computer does its own way: keeping the pass where only you can read it,
//! opening a page in the browser, room on a disk, and the entry in Settings > Apps.

use std::path::{Path, PathBuf};

/// Where the launcher keeps what's yours and not the game's: the pass, and how loud the trailer is.
pub fn mine() -> PathBuf {
    let base = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "XDG_DATA_HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Redmarch Launcher")
}

pub use imp::*;

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::{
        Win32::{
            Foundation::{HLOCAL, LocalFree},
            Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
            Storage::FileSystem::GetDiskFreeSpaceExW,
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        },
        core::{HSTRING, PCWSTR, w},
    };
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
    }

    /// Copies out what Windows made, and gives its memory back.
    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            v
        }
    }

    /// Locked with this person's own Windows key: nobody else on this computer can open it, and
    /// it's no use on another one.
    pub fn seal(b: &[u8]) -> Option<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(&blob(b), PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take(out))
        }
    }

    pub fn unseal(b: &[u8]) -> Option<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(&blob(b), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take(out))
        }
    }

    pub fn open(url: &str) {
        if url.starts_with("https://") {
            unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
        }
    }

    /// A folder or a file of ours, in whatever opens those.
    pub fn show(at: &Path) {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(at), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    }

    pub fn free(dir: &Path) -> Option<u64> {
        let mut free = 0u64;
        unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None).ok()? };
        Some(free)
    }

    /// Settings > Apps says which build it is.
    pub fn updated(build: &str, size: u64) {
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\EscapeFromRedmarch", winreg::enums::KEY_SET_VALUE) {
            _ = k.set_value("DisplayVersion", &format!("Demo build {build}"));
            _ = k.set_value("EstimatedSize", &((size >> 10) as u32));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn seal(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn unseal(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn open(url: &str) {
        println!("open {url}");
    }
    pub fn show(at: &Path) {
        println!("show {}", at.display());
    }
    pub fn free(_: &Path) -> Option<u64> {
        None
    }
    pub fn updated(_: &str, _: u64) {}
}
