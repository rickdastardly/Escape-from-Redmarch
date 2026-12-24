//! What only Windows has: the usual place for games, room on a disk, shortcuts, and the entry in
//! Settings > Apps that takes the game off again. Elsewhere these do nothing, so the rest can be
//! tried out anywhere.

use std::path::{Path, PathBuf};

/// Where to put the game if nobody says otherwise: your own programs folder, which needs no
/// administrator.
pub fn usual_place() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    imp::last_place().unwrap_or_else(|| base.join("Programs").join(crate::work::GAME))
}

pub use imp::*;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::work::{GAME, THE_LAUNCHER, front};
    use windows::{
        Win32::{
            Storage::FileSystem::GetDiskFreeSpaceExW,
            System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile},
            UI::Shell::{IShellLinkW, ShellLink},
        },
        core::{HSTRING, Interface},
    };
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\EscapeFromRedmarch";

    pub fn last_place() -> Option<PathBuf> {
        let at: String = RegKey::predef(HKEY_CURRENT_USER).open_subkey(ENTRY).ok()?.get_value("InstallLocation").ok()?;
        Some(PathBuf::from(at)).filter(|p| p.is_dir())
    }

    pub fn free(dir: &Path) -> Option<u64> {
        let mut free = 0u64;
        unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None).ok()? };
        Some(free)
    }

    fn link(at: &Path, to: &Path) -> windows::core::Result<()> {
        unsafe {
            // (It may be set up already, which is just as good.)
            _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(to))?;
            if let Some(d) = to.parent() {
                l.SetWorkingDirectory(&HSTRING::from(d))?;
            }
            l.SetDescription(&HSTRING::from(GAME))?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
        }
    }

    fn start_menu() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{GAME}.lnk")))
    }

    fn desktop() -> Option<PathBuf> {
        // (It may have been moved, into OneDrive say.)
        let folders = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders").ok();
        let home = std::env::var("USERPROFILE").ok()?;
        let at = folders.and_then(|k| k.get_value::<String, _>("Desktop").ok()).map(|d| d.replace("%USERPROFILE%", &home)).unwrap_or(format!(r"{home}\Desktop"));
        Some(PathBuf::from(at).join(format!("{GAME}.lnk")))
    }

    /// Shortcuts, and a line in Settings > Apps.
    pub fn settle_in(dir: &Path, on_desktop: bool) {
        if let Some(l) = start_menu() {
            _ = link(&l, &front(dir));
        }
        if let Some(l) = desktop() {
            if on_desktop {
                _ = link(&l, &front(dir));
            }
        }
        let remover = dir.join("Uninstall.exe");
        if let Ok(me) = std::env::current_exe()
            && me != remover
        {
            _ = std::fs::copy(me, &remover);
        }
        if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(ENTRY) {
            let text = |n: &str, v: String| _ = k.set_value(n, &v);
            text("DisplayName", GAME.into());
            text("DisplayIcon", front(dir).display().to_string());
            text("InstallLocation", dir.display().to_string());
            text("UninstallString", format!("\"{}\" --uninstall", remover.display()));
            text("Publisher", GAME.into());
            text("DisplayVersion", THE_LAUNCHER.build_here(dir).map_or("Demo".into(), |b| format!("Demo build {b}")));
            _ = k.set_value("NoModify", &1u32);
            _ = k.set_value("NoRepair", &1u32);
            _ = k.set_value("EstimatedSize", &((crate::work::weight(dir) >> 10) as u32));
        }
    }

    pub fn move_out() {
        for l in [start_menu(), desktop()].into_iter().flatten() {
            _ = std::fs::remove_file(l);
        }
        _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey(ENTRY);
        // What the launcher kept, so that nobody's still logged in on this computer.
        if let Some(d) = std::env::var_os("LOCALAPPDATA") {
            _ = std::fs::remove_dir_all(PathBuf::from(d).join("Redmarch Launcher"));
        }
    }

    /// A program can't delete itself, or the folder it was started in: carry on from a copy in the
    /// temporary folder.
    pub fn step_aside(dir: &Path) -> bool {
        let copy = std::env::temp_dir().join("EscapeFromRedmarch-Uninstall.exe");
        std::env::current_exe().and_then(|me| std::fs::copy(me, &copy)).and_then(|_| std::process::Command::new(&copy).arg("--uninstall").arg(dir).current_dir(std::env::temp_dir()).spawn()).is_ok()
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn last_place() -> Option<PathBuf> {
        None
    }
    pub fn free(_: &Path) -> Option<u64> {
        None
    }
    pub fn settle_in(_: &Path, _: bool) {}
    pub fn move_out() {}
    pub fn step_aside(_: &Path) -> bool {
        false
    }
}
