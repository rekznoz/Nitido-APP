//! Windows services. Only third-party ones and the few Windows ones listed with a reason in
//! `rules/services.toml` can be changed; the exact previous start type is kept for the way back.
use std::io;

use serde::{Deserialize, Serialize};

use windows_sys::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
    QueryServiceConfig2W, QueryServiceConfigW, ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW,
    SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE,
    SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DESCRIPTION, SERVICE_DEMAND_START,
    SERVICE_DESCRIPTIONW, SERVICE_DISABLED, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG,
    SERVICE_RUNNING, SERVICE_STATE_ALL, SERVICE_WIN32,
};

use crate::autostart;
use crate::rules::Text;
use crate::startup::{Entry, Source};

struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by the service manager functions and closed once.
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn manager(access: u32) -> io::Result<Handle> {
    // SAFETY: null names select the local computer and the active database.
    let handle = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), access) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(Handle(handle))
}

fn open(manager: &Handle, name: &str, access: u32) -> io::Result<Handle> {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: valid manager handle and NUL-terminated name.
    let handle = unsafe { OpenServiceW(manager.0, wide.as_ptr(), access) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(Handle(handle))
}

/// # Safety
/// `text` must be null or point to a NUL-terminated UTF-16 string.
unsafe fn read(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut length = 0;
    while *text.add(length) != 0 {
        length += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
}

struct Config {
    start: u32,
    command: String,
    depends: Vec<String>,
}

fn config(service: &Handle) -> Option<Config> {
    // The documented maximum size of a service configuration, aligned for the structure.
    let mut buffer = vec![0u64; 1024];
    let mut needed = 0;
    let pointer = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    // SAFETY: the buffer is aligned and its size in bytes is passed.
    let ok = unsafe { QueryServiceConfigW(service.0, pointer, 8192, &mut needed) };
    if ok == 0 {
        return None;
    }
    // SAFETY: filled by the successful call; its strings point inside the buffer, and the
    // dependency list ends with an empty string.
    unsafe {
        let info = &*pointer;
        let mut depends = Vec::new();
        let mut next: *const u16 = info.lpDependencies;
        while !next.is_null() && *next != 0 {
            let name = read(next);
            next = next.add(name.encode_utf16().count() + 1);
            depends.push(name);
        }
        Some(Config {
            start: info.dwStartType,
            command: read(info.lpBinaryPathName),
            depends,
        })
    }
}

fn description(service: &Handle) -> String {
    let mut buffer = vec![0u64; 1024];
    let mut needed = 0;
    // SAFETY: aligned buffer with its size in bytes.
    let ok = unsafe {
        QueryServiceConfig2W(
            service.0,
            SERVICE_CONFIG_DESCRIPTION,
            buffer.as_mut_ptr().cast(),
            8192,
            &mut needed,
        )
    };
    if ok == 0 {
        return String::new();
    }
    // SAFETY: the structure written holds a pointer into the same buffer, or null.
    let text = unsafe { read((*buffer.as_ptr().cast::<SERVICE_DESCRIPTIONW>()).lpDescription) };
    // Unresolved resource references are not worth showing.
    if text.starts_with('@') {
        String::new()
    } else {
        text
    }
}

struct Raw {
    name: String,
    display: String,
    running: bool,
    config: Config,
    description: String,
}

/// Every user-mode service.
fn all() -> io::Result<Vec<Raw>> {
    let manager = manager(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE)?;
    let mut buffer = vec![0u64; 32 * 1024];
    let mut result = Vec::new();
    let mut resume = 0;
    loop {
        let (mut needed, mut count) = (0, 0);
        // SAFETY: aligned buffer with its size in bytes; output pointers are valid.
        let ok = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut needed,
                &mut count,
                &mut resume,
                std::ptr::null(),
            )
        };
        let error = io::Error::last_os_error();
        // 234: more data follows.
        if ok == 0 && error.raw_os_error() != Some(234) {
            return Err(error);
        }
        // SAFETY: the call wrote `count` entries at the start of the buffer.
        let entries = unsafe {
            std::slice::from_raw_parts(
                buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            )
        };
        for entry in entries {
            // SAFETY: both names are NUL-terminated strings inside the buffer.
            let (name, display) = unsafe { (read(entry.lpServiceName), read(entry.lpDisplayName)) };
            if let Ok(service) = open(&manager, &name, SERVICE_QUERY_CONFIG) {
                if let Some(config) = config(&service) {
                    result.push(Raw {
                        name,
                        display,
                        running: entry.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING,
                        config,
                        description: description(&service),
                    });
                }
            }
        }
        if ok != 0 {
            return Ok(result);
        }
    }
}

/// Never changed, whatever the rest of the checks conclude: security, updates and the services
/// Windows cannot work without.
const NEVER: [&str; 16] = [
    "windefend",
    "wdnissvc",
    "sense",
    "mdcoresvc",
    "securityhealthservice",
    "wscsvc",
    "mpssvc",
    "bfe",
    "wuauserv",
    "usosvc",
    "waasmedicsvc",
    "bits",
    "cryptsvc",
    "trustedinstaller",
    "rpcss",
    "eventlog",
];

pub fn never_changed(name: &str) -> bool {
    NEVER.iter().any(|n| n.eq_ignore_ascii_case(name))
}

pub fn third_party(command: &str) -> bool {
    let windows = crate::folders::windows().to_string_lossy().to_lowercase();
    let command = command.to_lowercase().replace('"', "");
    let command = command.trim_start_matches(r"\??\");
    !(command.starts_with(&windows)
        || command.starts_with(r"\systemroot")
        || command.starts_with("system32")
        || command.starts_with("%systemroot%")
        || command.starts_with("%windir%"))
}

/// Automatic and manual services whose program lives outside the Windows folder.
pub fn list() -> Vec<Entry> {
    all()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.config.start == SERVICE_AUTO_START || s.config.start == SERVICE_DEMAND_START)
        .filter(|s| third_party(&s.config.command) && !never_changed(&s.name))
        .map(|s| {
            Entry::new(
                Source::Service,
                &s.name,
                s.display,
                s.config.command,
                s.config.start == SERVICE_AUTO_START,
            )
        })
        .collect()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    /// "manual" or "disabled".
    pub suggested: String,
    pub info: Text,
    pub effect: Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    service: Vec<Rule>,
}

pub fn rules() -> Vec<Rule> {
    // Embedded at compile time; a test guarantees it parses.
    toml::from_str::<Rules>(include_str!("../rules/services.toml"))
        .expect("built-in service rules are valid")
        .service
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub name: String,
    pub display: String,
    pub description: String,
    pub command: String,
    pub start: u32,
    pub running: bool,
    pub depends: Vec<String>,
    /// Services that need this one.
    pub dependents: Vec<String>,
    pub third_party: bool,
    /// The program of a third-party service no longer exists.
    pub missing: bool,
    pub protected: bool,
    pub changeable: bool,
    pub rule: Option<Rule>,
}

pub fn catalog() -> Vec<Service> {
    let raw = all().unwrap_or_default();
    let mut rules = rules();
    // Servers are commonly administered through the remote registry.
    if crate::system::is_server() {
        rules.retain(|r| r.name != "RemoteRegistry");
    }
    let mut services: Vec<Service> = raw
        .iter()
        .map(|s| {
            let third_party = third_party(&s.config.command);
            let rule = rules
                .iter()
                .find(|r| r.name.eq_ignore_ascii_case(&s.name))
                .cloned();
            let program = third_party
                .then(|| autostart::executable_of(&s.config.command))
                .flatten()
                .filter(|p| p.is_absolute());
            let protected = third_party
                && autostart::essential(&s.display, program.as_deref(), &s.config.command);
            Service {
                name: s.name.clone(),
                display: s.display.clone(),
                description: s.description.clone(),
                command: s.config.command.clone(),
                start: s.config.start,
                running: s.running,
                depends: s.config.depends.clone(),
                dependents: raw
                    .iter()
                    .filter(|o| {
                        o.config
                            .depends
                            .iter()
                            .any(|d| d.eq_ignore_ascii_case(&s.name))
                    })
                    .map(|o| o.display.clone())
                    .collect(),
                third_party,
                missing: program.as_deref().is_some_and(|p| !p.exists()),
                protected,
                // Drivers' start types (boot, system) are never touched.
                changeable: (SERVICE_AUTO_START..=SERVICE_DISABLED).contains(&s.config.start)
                    && !protected
                    && !never_changed(&s.name)
                    && (third_party || rule.is_some()),
                rule,
            }
        })
        .collect();
    services.sort_by_key(|s| s.display.to_lowercase());
    services
}

pub fn changeable(name: &str) -> bool {
    catalog().iter().any(|s| s.name == name && s.changeable)
}

pub fn start_type(name: &str) -> Option<u32> {
    let manager = manager(SC_MANAGER_CONNECT).ok()?;
    let service = open(&manager, name, SERVICE_QUERY_CONFIG).ok()?;
    config(&service).map(|c| c.start)
}

/// Automatic, manual or disabled. Callers decide which services may be changed.
pub fn set_start_type(name: &str, start: u32) -> io::Result<()> {
    if !(SERVICE_AUTO_START..=SERVICE_DISABLED).contains(&start) {
        return Err(io::Error::other("unsupported start type"));
    }
    let manager = manager(SC_MANAGER_CONNECT)?;
    let service = open(&manager, name, SERVICE_CHANGE_CONFIG | SERVICE_QUERY_CONFIG)?;
    // SAFETY: null pointers and SERVICE_NO_CHANGE leave every other setting as it is.
    let ok = unsafe {
        ChangeServiceConfigW(
            service.0,
            SERVICE_NO_CHANGE,
            start,
            SERVICE_NO_CHANGE,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if config(&service).map(|c| c.start) != Some(start) {
        return Err(io::Error::other("the change could not be verified"));
    }
    Ok(())
}
