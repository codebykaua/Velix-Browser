//! Shortcuts that open an installed site ([`crate::webapps`]): one on the desktop, one in the Start menu.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{GUID, HSTRING, Interface};

use crate::downloads::unique_path;

/// Whether sites can be installed. The program of a package has no path that a shortcut could name.
pub const SITE_SHORTCUTS: bool = !crate::branding::FROM_STORE;

/// Files that start this program with `argument`. A file that is there already is never replaced. An
/// error when there is no place for any.
pub fn create_site_shortcuts(name: &str, argument: &str, icon: Option<&Path>) -> io::Result<Vec<PathBuf>> {
    let program = std::env::current_exe()?;
    let mut made = Vec::new();
    let mut error = None;
    for folder in [&FOLDERID_Desktop, &FOLDERID_Programs] {
        match folder_path(folder).and_then(|dir| write_shortcut(&dir, name, &program, argument, icon)) {
            Ok(file) => made.push(file),
            Err(e) => error = Some(e),
        }
    }
    match error {
        Some(e) if made.is_empty() => Err(e),
        Some(e) => {
            tracing::warn!("only one shortcut was made: {e}");
            Ok(made)
        }
        None => Ok(made),
    }
}

fn folder_path(folder: &GUID) -> io::Result<PathBuf> {
    // SAFETY: the text belongs to us and is freed once it was copied.
    unsafe {
        let raw = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None::<HANDLE>)?;
        let path = raw.to_hstring();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(PathBuf::from(path.to_os_string()))
    }
}

fn write_shortcut(dir: &Path, name: &str, program: &Path, argument: &str, icon: Option<&Path>) -> io::Result<PathBuf> {
    let file = unique_path(dir, &format!("{}.lnk", name.replace(['/', '\\'], "-")), Path::exists, &HashSet::new());
    // SAFETY: COM is initialized on the thread of the windows; every text lives until the call ends.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        link.SetArguments(&HSTRING::from(argument))?;
        link.SetDescription(&HSTRING::from(name))?;
        link.SetIconLocation(&HSTRING::from(icon.unwrap_or(program)), 0)?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_path()), true)?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, STGM_READ};

    use super::*;

    #[test]
    fn a_shortcut_starts_the_program_with_the_site() {
        // SAFETY: once for the thread of this test, which ends with it.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().unwrap();
        let dir = std::env::temp_dir().join(format!("shortcuts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = std::env::current_exe().unwrap();
        let make = || write_shortcut(&dir, "Correio: Ação/x", &program, "--app=00000000000000ab", None).unwrap();
        let (first, second) = (make(), make());
        assert!(first != second && first.exists() && second.exists(), "no file is replaced");
        assert_eq!(first.parent(), Some(dir.as_path()));

        // SAFETY: the buffer is as long as the call is told.
        let argument = unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.cast::<IPersistFile>().unwrap().Load(&HSTRING::from(first.as_path()), STGM_READ).unwrap();
            let mut text = [0u16; 260];
            link.GetArguments(&mut text).unwrap();
            String::from_utf16_lossy(&text)
        };
        assert_eq!(argument.trim_end_matches('\0'), "--app=00000000000000ab");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
