//! Key remapping with the "Scancode Map" registry value Windows itself reads at startup: no driver,
//! no hook, and nothing watches what is typed.
use std::io;

use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY};
use winreg::{RegKey, RegValue};

const LAYOUT: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layout";
const VALUE: &str = "Scancode Map";

/// Keys that can be remapped. Letters and numbers are left out on purpose.
pub const KEYS: [(&str, u16); 33] = [
    ("Esc", 0x01),
    ("Tab", 0x0F),
    ("CapsLock", 0x3A),
    ("LShift", 0x2A),
    ("RShift", 0x36),
    ("LCtrl", 0x1D),
    ("RCtrl", 0xE01D),
    ("LAlt", 0x38),
    ("RAlt", 0xE038),
    ("LWin", 0xE05B),
    ("RWin", 0xE05C),
    ("Menu", 0xE05D),
    ("Insert", 0xE052),
    ("Delete", 0xE053),
    ("Home", 0xE047),
    ("End", 0xE04F),
    ("PageUp", 0xE049),
    ("PageDown", 0xE051),
    ("NumLock", 0x45),
    ("ScrollLock", 0x46),
    ("F1", 0x3B),
    ("F2", 0x3C),
    ("F3", 0x3D),
    ("F4", 0x3E),
    ("F5", 0x3F),
    ("F6", 0x40),
    ("F7", 0x41),
    ("F8", 0x42),
    ("F9", 0x43),
    ("F10", 0x44),
    ("F11", 0x57),
    ("F12", 0x58),
    ("Disabled", 0),
];

/// `(physical key, what it should produce)`.
pub type Mapping = Vec<(u16, u16)>;

fn known(code: u16) -> bool {
    KEYS.iter().any(|k| k.1 == code)
}

/// Refuses maps that could leave the computer without Ctrl, Alt or Delete (needed to sign in).
pub fn check(mapping: &[(u16, u16)]) -> io::Result<()> {
    let fail = |text: &str| Err(io::Error::other(text.to_string()));
    if mapping.len() > KEYS.len() {
        return fail("too many keys");
    }
    let mut seen = Vec::new();
    for &(from, to) in mapping {
        if from == 0 || !known(from) || !known(to) || seen.contains(&from) {
            return fail("invalid or repeated key");
        }
        seen.push(from);
    }
    if !keeps_sign_in(mapping) {
        return fail("Ctrl, Alt and Delete must stay available");
    }
    Ok(())
}

/// Ctrl, Alt and Delete can still be typed with this map.
pub fn keeps_sign_in(mapping: &[(u16, u16)]) -> bool {
    let produced =
        |code: u16| mapping.iter().any(|m| m.1 == code) || !mapping.iter().any(|m| m.0 == code);
    let ctrl = produced(0x1D) || produced(0xE01D);
    let alt = produced(0x38) || produced(0xE038);
    ctrl && alt && produced(0xE053)
}

pub fn encode(mapping: &[(u16, u16)]) -> Vec<u8> {
    let mut bytes = vec![0; 8];
    bytes.extend((mapping.len() as u32 + 1).to_le_bytes());
    for &(from, to) in mapping {
        bytes.extend(to.to_le_bytes());
        bytes.extend(from.to_le_bytes());
    }
    bytes.extend([0; 4]);
    bytes
}

/// `None` when the bytes are not a well formed map.
pub fn decode(bytes: &[u8]) -> Option<Mapping> {
    if bytes.len() < 16 || bytes.len() > 1024 || bytes[..8] != [0; 8] {
        return None;
    }
    let count = u32::from_le_bytes(bytes[8..12].try_into().ok()?) as usize;
    if count == 0 || bytes.len() != 12 + count * 4 || bytes[bytes.len() - 4..] != [0; 4] {
        return None;
    }
    Some(
        bytes[12..bytes.len() - 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| {
                (
                    u16::from_le_bytes([c[2], c[3]]),
                    u16::from_le_bytes([c[0], c[1]]),
                )
            })
            .collect(),
    )
}

/// The raw value now in the registry. Reading needs no administrator rights.
pub fn current() -> io::Result<Option<Vec<u8>>> {
    let raw = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(LAYOUT, KEY_QUERY_VALUE)?
        .get_raw_value(VALUE);
    match raw {
        Ok(value) => Ok(Some(value.bytes.into_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Writes a well formed map, or removes it. Takes effect after a restart.
pub fn write(bytes: Option<&[u8]>) -> io::Result<()> {
    // Also for a map saved by another tool and put back: never one that locks the user out.
    if bytes.is_some_and(|b| !decode(b).is_some_and(|m| keeps_sign_in(&m))) {
        return Err(io::Error::other("malformed or unsafe key map"));
    }
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(LAYOUT, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    match bytes {
        Some(bytes) => key.set_raw_value(
            VALUE,
            &RegValue {
                bytes: bytes.into(),
                vtype: REG_BINARY,
            },
        ),
        None => match key.delete_value(VALUE) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        },
    }
}
