//! Windows' own folders, asked to Windows: another program can change the environment variables
//! a process inherits.
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

pub fn windows() -> PathBuf {
    let mut buffer = [0u16; 300];
    // SAFETY: the buffer length is passed.
    let length =
        unsafe { GetSystemWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if length == 0 || length >= buffer.len() {
        return r"C:\Windows".into();
    }
    OsString::from_wide(&buffer[..length]).into()
}

pub fn system32() -> PathBuf {
    windows().join("System32")
}
