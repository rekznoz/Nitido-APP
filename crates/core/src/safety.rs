//! Which folders may be cleaned, and deletion through a verified handle.
use std::ffi::c_void;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FileDispositionInfo, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// Lower-cased components of an absolute local path, or `None` if it is not one.
fn parts(path: &Path) -> Option<Vec<String>> {
    let mut components = path.components();
    let drive = match components.next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => (d as char).to_ascii_lowercase(),
            _ => return None,
        },
        _ => return None,
    };
    if components.next()? != Component::RootDir {
        return None;
    }
    let mut result = vec![format!("{drive}:")];
    for component in components {
        match component {
            Component::Normal(name) => result.push(name.to_string_lossy().to_lowercase()),
            _ => return None,
        }
    }
    Some(result)
}

/// True when `path` is strictly inside `root`.
pub fn is_within(root: &Path, path: &Path) -> bool {
    match (parts(root), parts(path)) {
        (Some(r), Some(p)) => p.len() > r.len() && p.starts_with(&r),
        _ => false,
    }
}

/// Spells out 8.3 names (`PROGRA~1`), which Windows accepts but never reports back. Junctions
/// are not followed. A path that cannot be expanded is returned as it is.
fn long(path: &Path) -> PathBuf {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut buffer = vec![0u16; 32768];
    // SAFETY: a NUL-terminated input and the length of the output buffer are passed.
    let length =
        unsafe { GetLongPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) }
            as usize;
    if length == 0 || length >= buffer.len() {
        return path.to_path_buf();
    }
    std::ffi::OsString::from_wide(&buffer[..length]).into()
}

pub fn is_safe_root(root: &Path) -> bool {
    let Some(candidate) = parts(&long(root)) else {
        return false;
    };
    if candidate.len() < 2 {
        return false;
    }
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);

    // A protected folder, or anything that contains one, can never be a root.
    let containers = [
        Some(crate::folders::windows()),
        env("ProgramFiles"),
        env("ProgramFiles(x86)"),
        env("ProgramData"),
        dirs::home_dir(),
        dirs::data_local_dir(),
        dirs::data_dir(),
    ];
    let contains_protected = containers
        .iter()
        .flatten()
        .filter_map(|p| parts(&long(p)))
        .any(|p| p.starts_with(&candidate));

    // Nothing inside these can be a root either.
    let trees = [
        Some(crate::folders::system32()),
        Some(crate::folders::windows().join("SysWOW64")),
        dirs::document_dir(),
        dirs::desktop_dir(),
        dirs::picture_dir(),
        dirs::audio_dir(),
        dirs::video_dir(),
        dirs::download_dir(),
    ];
    let inside_forbidden = trees
        .iter()
        .flatten()
        .filter_map(|p| parts(&long(p)))
        .any(|p| candidate.starts_with(&p));

    !contains_protected && !inside_forbidden
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Deleted,
    Missing,
    InUse,
    Denied,
    Changed,
    Outside,
    Failed,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by CreateFileW and is closed exactly once.
        unsafe { CloseHandle(self.0) };
    }
}

fn from_last_error() -> Outcome {
    // SAFETY: reads the calling thread's last error code.
    match unsafe { GetLastError() } {
        2 | 3 => Outcome::Missing,
        32 | 33 => Outcome::InUse,
        5 => Outcome::Denied,
        _ => Outcome::Failed,
    }
}

/// Deletes `path` only if it is still the previewed file and really lives under `root`.
/// Checks and deletion act on the same handle. With `commit` false nothing is modified.
pub fn delete_file(root: &Path, path: &Path, size: u64, modified: u64, commit: bool) -> Outcome {
    if !is_within(root, path) {
        return Outcome::Outside;
    }
    let mut wide: Vec<u16> = r"\\?\".encode_utf16().collect();
    wide.extend(path.as_os_str().encode_wide());
    wide.push(0);

    // SAFETY: `wide` is a NUL-terminated string that outlives the call.
    let raw = unsafe {
        CreateFileW(
            wide.as_ptr(),
            DELETE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return from_last_error();
    }
    let handle = Handle(raw);

    // SAFETY: the structure is plain data, filled by the call below.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: valid handle and output pointer.
    if unsafe { GetFileInformationByHandle(handle.0, &mut info) } == 0 {
        return Outcome::Failed;
    }
    if info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Outcome::Changed;
    }
    let actual_size = (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow);
    let time = info.ftLastWriteTime;
    let actual_time = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    if actual_size != size || actual_time != modified {
        return Outcome::Changed;
    }

    let mut buffer = vec![0u16; 32768];
    // SAFETY: the buffer length passed matches the allocation.
    let length =
        unsafe { GetFinalPathNameByHandleW(handle.0, buffer.as_mut_ptr(), buffer.len() as u32, 0) }
            as usize;
    if length == 0 || length >= buffer.len() {
        return Outcome::Failed;
    }
    let final_path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]));
    // The final path always uses long names.
    if !is_within(&long(root), &final_path) {
        return Outcome::Outside;
    }
    if !commit {
        return Outcome::Deleted;
    }

    // SAFETY: plain data structure of the size passed to the call.
    let mut disposition: FILE_DISPOSITION_INFO = unsafe { std::mem::zeroed() };
    disposition.DeleteFile = 1;
    // SAFETY: valid handle opened with DELETE access.
    let ok = unsafe {
        SetFileInformationByHandle(
            handle.0,
            FileDispositionInfo,
            std::ptr::from_ref(&disposition).cast::<c_void>(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if ok != 0 {
        Outcome::Deleted
    } else {
        from_last_error()
    }
}
