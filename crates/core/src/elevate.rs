//! Changes that need administrator rights. The program starts a second, elevated copy of itself
//! through UAC that performs exactly one request from a closed list and exits. That copy validates
//! everything again: it trusts nothing the unprivileged one decided.
use std::io;
use std::os::windows::ffi::OsStrExt;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

use crate::autostart;
use crate::keymap::{self, Mapping};
use crate::repair::{self, Repair};
use crate::startup::Previous;
use crate::tune::{Change, Undo};

pub const FLAG: &str = "--elevated";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    SetStartup {
        id: String,
        enabled: bool,
    },
    RestoreStartup(Previous),
    Apply(Vec<Change>),
    Undo(Undo),
    Repair(Repair),
    /// A new key map built here from allowed keys; `None` removes it.
    Keymap(Option<Mapping>),
    /// A saved value to put back.
    RestoreKeymap(Option<Vec<u8>>),
}

/// Hexadecimal JSON: no quoting rules to get wrong on the command line.
pub fn encode(request: &Request) -> String {
    serde_json::to_vec(request)
        .unwrap_or_default()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn decode(text: &str) -> Option<Request> {
    if !text.len().is_multiple_of(2) || text.len() > 32_000 || !text.is_ascii() {
        return None;
    }
    let bytes = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    serde_json::from_slice(&bytes).ok()
}

/// Runs a request in this process and returns its exit code.
pub fn perform(argument: &str) -> i32 {
    let result = match decode(argument) {
        Some(Request::SetStartup { id, enabled }) => autostart::set_enabled(&id, enabled),
        Some(Request::RestoreStartup(previous)) => autostart::restore(&previous),
        // Every change is tried; the caller checks which ones took effect.
        Some(Request::Apply(changes)) => {
            // Collected first so that a failure does not stop the rest.
            let results: Vec<_> = changes.iter().map(Change::apply).collect();
            results.into_iter().collect()
        }
        Some(Request::Undo(undo)) => undo.apply(),
        Some(Request::Repair(tool)) => return repair::run_in_console(&tool),
        Some(Request::Keymap(mapping)) => mapping
            .as_deref()
            .map_or(Ok(()), keymap::check)
            .and_then(|()| keymap::write(mapping.as_deref().map(keymap::encode).as_deref())),
        Some(Request::RestoreKeymap(bytes)) => keymap::write(bytes.as_deref()),
        None => return 2,
    };
    i32::from(result.is_err())
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// Asks Windows to run the request elevated and waits for it. UAC is shown by Windows.
pub fn run(request: &Request) -> io::Result<()> {
    match run_for_code(request)? {
        0 => Ok(()),
        _ => Err(io::Error::other("the elevated operation failed")),
    }
}

/// As `run`, returning the exit code of the elevated copy.
pub fn run_for_code(request: &Request) -> io::Result<u32> {
    let program = wide(std::env::current_exe()?.as_os_str());
    let parameters = wide(format!("{FLAG} {}", encode(request)).as_ref());
    let verb = wide("runas".as_ref());

    // SAFETY: plain data structure; the fields used are set below.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = program.as_ptr();
    info.lpParameters = parameters.as_ptr();
    // Repair tools show their progress in a console of their own.
    info.nShow = match request {
        Request::Repair(_) => SW_SHOWNORMAL,
        _ => SW_HIDE,
    };
    // SAFETY: the strings outlive the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
        let error = io::Error::last_os_error();
        // 1223: the user said no to the UAC prompt.
        return Err(if error.raw_os_error() == Some(1223) {
            io::Error::other("cancelled")
        } else {
            error
        });
    }
    let mut code = 1;
    // SAFETY: a valid process handle returned above, closed once after use.
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
    }
    Ok(code)
}
