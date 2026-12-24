//! The applications Windows shows in Start, from the shell's own "Applications" folder.
use std::os::windows::ffi::OsStrExt;

use serde::Serialize;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    DIB_RGB_COLORS,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, IShellItemImageFactory,
    SHCreateItemFromParsingName, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};

use crate::com::Com;

const FOLDER: &str = "shell:AppsFolder";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
}

fn name_of(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: the returned string is read and freed once.
    unsafe {
        let pointer: PWSTR = item.GetDisplayName(kind).ok()?;
        let text = pointer.to_string().ok();
        CoTaskMemFree(Some(pointer.0.cast()));
        text
    }
}

pub fn apps() -> windows::core::Result<Vec<App>> {
    let _com = Com::start();
    let mut result = Vec::new();
    // SAFETY: COM is initialized; every interface is used from this thread.
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(FOLDER), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            let mut count = 0;
            items.Next(&mut next, Some(&mut count))?;
            let Some(item) = next[0].take().filter(|_| count == 1) else {
                break;
            };
            let id = name_of(&item, SIGDN_PARENTRELATIVEPARSING);
            let name = name_of(&item, SIGDN_NORMALDISPLAY);
            if let (Some(id), Some(name)) = (id, name) {
                result.push(App { id, name });
            }
        }
    }
    result.sort_by_key(|a| a.name.to_lowercase());
    Ok(result)
}

/// Opens an application of the list. An id that is not in it is refused.
pub fn launch(id: &str) -> std::io::Result<()> {
    let listed = apps().map_err(|e| std::io::Error::other(e.message()))?;
    if !listed.iter().any(|a| a.id == id) {
        return Err(std::io::Error::other("unknown application"));
    }
    let explorer = crate::folders::windows().join("explorer.exe");
    let target: std::ffi::OsString = format!(r"{FOLDER}\{id}").into();
    debug_assert!(target.encode_wide().count() > FOLDER.len());
    std::process::Command::new(explorer).arg(target).spawn()?;
    Ok(())
}

/// The application's icon as a PNG `data:` address.
pub fn icon(id: &str) -> Option<String> {
    let _com = Com::start();
    // SAFETY: COM is initialized; the bitmap and screen context are released below.
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(format!(r"{FOLDER}\{id}")), None).ok()?;
        let bitmap = factory
            .GetImage(
                SIZE { cx: 96, cy: 96 },
                SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY,
            )
            .ok()?;
        let mut shape = BITMAP::default();
        let read = GetObjectW(
            bitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(std::ptr::addr_of_mut!(shape).cast()),
        );
        let (width, height) = (shape.bmWidth, shape.bmHeight);
        if read == 0 || !(1..=512).contains(&width) || !(1..=512).contains(&height) {
            let _ = DeleteObject(bitmap.into());
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let screen = GetDC(None);
        let lines = GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        let _ = DeleteObject(bitmap.into());
        if lines != height {
            return None;
        }
        // BGRA with premultiplied alpha, to the straight RGBA that PNG expects. An icon without
        // any alpha is opaque.
        let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            if opaque {
                p[3] = 255;
            } else if p[3] != 0 && p[3] != 255 {
                let alpha = u32::from(p[3]);
                for channel in &mut p[..3] {
                    *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
                }
            }
        }
        Some(format!(
            "data:image/png;base64,{}",
            base64(&png(width as u32, height as u32, &pixels))
        ))
    }
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |mut c, &b| {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
        c
    })
}

/// A PNG with uncompressed deflate blocks: icons are small and never leave the computer.
pub fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    for row in rgba.chunks_exact(width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut data = vec![0x78, 0x01];
    let blocks = raw.chunks(65_535).count();
    for (index, block) in raw.chunks(65_535).enumerate() {
        data.push(u8::from(index + 1 == blocks));
        let length = block.len() as u16;
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend_from_slice(block);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    data.extend((b << 16 | a).to_be_bytes());

    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);

    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, content) in [(b"IHDR", header), (b"IDAT", data), (b"IEND", Vec::new())] {
        file.extend((content.len() as u32).to_be_bytes());
        let mut chunk = kind.to_vec();
        chunk.extend(content);
        file.extend(&chunk);
        file.extend(crc(&chunk).to_be_bytes());
    }
    file
}

pub fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut value = 0u32;
        for i in 0..3 {
            value = value << 8 | u32::from(chunk.get(i).copied().unwrap_or(0));
        }
        for i in 0..4 {
            if i <= chunk.len() {
                text.push(char::from(SET[(value >> (18 - 6 * i) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}
