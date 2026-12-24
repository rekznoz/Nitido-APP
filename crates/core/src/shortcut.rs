//! Where a `.lnk` shortcut points.
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

use crate::com::Com;

pub fn target(link: &Path) -> Option<PathBuf> {
    if !link
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
    {
        return None;
    }
    let _com = Com::start();
    let wide: Vec<u16> = link.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = [0u16; 1024];
    // SAFETY: loads the shortcut read-only; the buffers outlive the calls.
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = shell.cast().ok()?;
        file.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        shell.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
    }
    let length = buffer.iter().position(|&c| c == 0)?;
    (length > 0).then(|| std::ffi::OsString::from_wide(&buffer[..length]).into())
}
