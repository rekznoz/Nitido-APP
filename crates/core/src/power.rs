//! Power plans, through the official power management functions.
use std::io;

use serde::Serialize;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::System::Power::{
    PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme,
    ACCESS_SCHEME,
};

#[derive(Debug, Clone, Serialize)]
pub struct Scheme {
    pub id: String,
    pub name: String,
    pub active: bool,
}

fn text(g: &GUID) -> String {
    let d = g.data4;
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

fn guids() -> Vec<GUID> {
    let mut result = Vec::new();
    for index in 0..64 {
        // SAFETY: a GUID is plain data.
        let mut guid: GUID = unsafe { std::mem::zeroed() };
        let mut size = std::mem::size_of::<GUID>() as u32;
        // SAFETY: the buffer has the size passed; null selects every scheme.
        let status = unsafe {
            PowerEnumerate(
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                ACCESS_SCHEME,
                index,
                std::ptr::addr_of_mut!(guid).cast(),
                &mut size,
            )
        };
        if status != 0 {
            break;
        }
        result.push(guid);
    }
    result
}

fn name(guid: &GUID) -> String {
    let mut buffer = [0u16; 256];
    let mut size = 512u32;
    // SAFETY: the buffer size in bytes is passed.
    let status = unsafe {
        PowerReadFriendlyName(
            std::ptr::null_mut(),
            guid,
            std::ptr::null(),
            std::ptr::null(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return text(guid);
    }
    let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

pub fn active() -> Option<String> {
    let mut pointer: *mut GUID = std::ptr::null_mut();
    // SAFETY: the function allocates the GUID, released below with LocalFree.
    unsafe {
        if PowerGetActiveScheme(std::ptr::null_mut(), &mut pointer) != 0 || pointer.is_null() {
            return None;
        }
        let id = text(&*pointer);
        LocalFree(pointer.cast());
        Some(id)
    }
}

pub fn schemes() -> Vec<Scheme> {
    let current = active();
    guids()
        .iter()
        .map(|g| Scheme {
            id: text(g),
            name: name(g),
            active: current.as_deref() == Some(text(g).as_str()),
        })
        .collect()
}

/// Only a plan that exists on this computer can be selected.
pub fn set_active(id: &str) -> io::Result<()> {
    let guid = guids()
        .into_iter()
        .find(|g| text(g) == id)
        .ok_or_else(|| io::Error::other("this power plan does not exist here"))?;
    // SAFETY: a GUID returned by the enumeration above.
    let status = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &guid) };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}
