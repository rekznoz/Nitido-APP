//! Recycle Bin, per drive, through the shell API.
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use serde::Serialize;
use windows_sys::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHFileOperationW, SHQueryRecycleBinW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION,
    FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHERB_NOCONFIRMATION,
    SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHFILEOPSTRUCTW, SHQUERYRBINFO,
};

#[derive(Debug, Clone, Serialize)]
pub struct Bin {
    pub drive: String,
    pub bytes: u64,
    pub items: u64,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Bins that hold something, for the given drive roots such as `C:\`.
pub fn query(drives: &[String]) -> Vec<Bin> {
    drives
        .iter()
        .filter_map(|drive| {
            // SAFETY: plain data structure; the size field is set as the API requires.
            let mut info: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
            info.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
            // SAFETY: NUL-terminated path and valid output pointer.
            let result = unsafe { SHQueryRecycleBinW(wide(drive).as_ptr(), &mut info) };
            let (bytes, items) = (info.i64Size, info.i64NumItems);
            (result == 0 && items > 0).then(|| Bin {
                drive: drive.clone(),
                bytes: bytes as u64,
                items: items as u64,
            })
        })
        .collect()
}

fn is_drive_root(drive: &str) -> bool {
    matches!(drive.as_bytes(), [letter, b':', b'\\'] if letter.is_ascii_alphabetic())
}

/// Permanently empties one drive's bin. An empty path would mean every drive, so it is refused.
pub fn empty(drive: &str) -> bool {
    if !is_drive_root(drive) {
        return false;
    }
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    // SAFETY: NUL-terminated path; no window handle is required.
    unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), wide(drive).as_ptr(), flags) == 0 }
}

/// Moves one file or folder to the Recycle Bin. If Windows could only destroy it (too big for the
/// bin), it asks the user first.
pub fn send(path: &Path) -> bool {
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    // The API reads wildcards and needs a full path: refuse anything else.
    if !path.is_absolute()
        || from
            .iter()
            .any(|&c| c == u16::from(b'*') || c == u16::from(b'?'))
    {
        return false;
    }
    // The list of names ends with an extra NUL.
    from.extend([0, 0]);
    // SAFETY: plain data structure; the fields used are set below.
    let mut operation: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    operation.wFunc = FO_DELETE;
    operation.pFrom = from.as_ptr();
    operation.fFlags =
        (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT)
            as u16;
    // SAFETY: `from` outlives the call and is doubly NUL-terminated.
    let result = unsafe { SHFileOperationW(&mut operation) };
    result == 0 && operation.fAnyOperationsAborted == 0 && !path.exists()
}
