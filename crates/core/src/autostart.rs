//! Everything that starts by itself, from one place: registry and folders, Store tasks, scheduled
//! tasks and third-party services.
use std::io;
use std::path::PathBuf;

use windows_sys::Win32::System::Services::{SERVICE_AUTO_START, SERVICE_DEMAND_START};

use crate::fileinfo;
use crate::startup::{Class, Entry, Previous, Source, Startup};
use crate::{apps, services, shortcut, tasks};

/// Parts of names, publishers or paths of software the computer needs: security, audio, drivers,
/// input devices and anti-cheat.
const ESSENTIAL: [&str; 27] = [
    "gameinput",
    "xbox input",
    "gaming services",
    "securityhealth",
    "windows defender",
    "antivirus",
    "malwarebytes",
    "kaspersky",
    "bitdefender",
    "eset",
    "avast",
    "avg technologies",
    "firewall",
    "vpn",
    "realtek",
    "dolby",
    "nahimic",
    "waves audio",
    "synaptics",
    "elantech",
    "nvidia corporation",
    "advanced micro devices",
    "intel corporation",
    "easyanticheat",
    "battleye",
    "riot vanguard",
    "bluetooth",
];
const OPTIONAL: [&str; 14] = [
    "update",
    "steam",
    "discord",
    "spotify",
    "onedrive",
    "teams",
    "skype",
    "zoom",
    "adobe",
    "epicgameslauncher",
    "epic games",
    "launcher",
    "helper",
    "itunes",
];

/// The program a command line starts, with `%VARIABLES%` expanded.
pub fn executable_of(command: &str) -> Option<PathBuf> {
    let mut expanded = String::new();
    let mut rest = command.trim();
    while let Some(start) = rest.find('%') {
        let Some(length) = rest[start + 1..].find('%') else {
            break;
        };
        expanded.push_str(&rest[..start]);
        match std::env::var(&rest[start + 1..start + 1 + length]) {
            Ok(value) => expanded.push_str(&value),
            Err(_) => expanded.push_str(&rest[start..start + length + 2]),
        }
        rest = &rest[start + length + 2..];
    }
    expanded.push_str(rest);
    let expanded = expanded.trim_start_matches(r"\??\");

    let path = if let Some(quoted) = expanded.strip_prefix('"') {
        quoted.split('"').next()?
    } else {
        // Unquoted paths may contain spaces: stop after the first ".exe".
        match expanded.to_ascii_lowercase().find(".exe") {
            Some(at) => &expanded[..at + 4],
            None => expanded,
        }
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Whether a service belongs to software the computer needs, by the same rule as startup entries.
pub fn essential(name: &str, program: Option<&std::path::Path>, command: &str) -> bool {
    let publisher = program.and_then(|p| fileinfo::version(p).company);
    let mut entry = Entry::new(
        Source::Service,
        name,
        name.to_string(),
        command.to_string(),
        true,
    );
    entry.publisher = publisher;
    classify(&mut entry);
    entry.protected
}

/// Fills publisher, orphan state, classification and protection from the program itself.
fn describe(entry: &mut Entry) {
    if entry.source == Source::StoreTask {
        return;
    }
    let mut program = executable_of(&entry.command);
    if matches!(entry.source, Source::UserFolder | Source::CommonFolder) {
        let file = PathBuf::from(&entry.command);
        program = shortcut::target(&file).or(Some(file));
    }
    if let Some(program) = program.filter(|p| p.is_absolute()) {
        entry.missing = !program.exists();
        entry.publisher = fileinfo::version(&program).company;
    }
    classify(entry);
}

fn classify(entry: &mut Entry) {
    let text = format!(
        "{} {} {}",
        entry.name,
        entry.publisher.as_deref().unwrap_or(""),
        entry.command
    )
    .to_lowercase();
    if entry.protected || ESSENTIAL.iter().any(|w| text.contains(w)) {
        // Updaters of those vendors are not needed to start the computer.
        if !entry.protected && text.contains("update") && !text.contains("antivirus") {
            entry.class = Class::Optional;
        } else {
            entry.class = Class::Essential;
            entry.protected = true;
            entry.toggleable = false;
        }
    } else if OPTIONAL.iter().any(|w| text.contains(w)) {
        entry.class = Class::Optional;
    }
}

/// Gives Store startup tasks the name and publisher of their application.
fn name_store_tasks(entries: &mut [Entry]) {
    let packages = apps::packages().unwrap_or_default();
    for entry in entries.iter_mut().filter(|e| e.source == Source::StoreTask) {
        let family = entry.command.split('\\').next().unwrap_or("");
        if let Some(app) = packages
            .iter()
            .find(|p| p.family.as_deref() == Some(family))
        {
            entry.name = app.name.clone();
            entry.publisher = Some(app.publisher.clone()).filter(|p| !p.is_empty());
        }
    }
}

pub fn list() -> Vec<Entry> {
    let mut entries = Startup::for_this_computer().list();
    entries.extend(tasks::list());
    entries.extend(services::list());
    entries.iter_mut().for_each(describe);
    name_store_tasks(&mut entries);
    entries.sort_by_key(|e| e.name.to_lowercase());
    entries
}

fn key(entry: &Entry) -> String {
    entry.id.split_once('|').map_or("", |(_, k)| k).to_string()
}

pub fn find(id: &str) -> Option<Entry> {
    list().into_iter().find(|e| e.id == id)
}

/// What a change to this entry would overwrite. Reading needs no administrator rights.
pub fn previous(entry: &Entry) -> Previous {
    let name = key(entry);
    let data = match entry.source {
        Source::Task => tasks::enabled(&name).map(|on| vec![u8::from(on)]),
        Source::Service => services::start_type(&name).map(|s| s.to_le_bytes().to_vec()),
        source => Startup::for_this_computer().stored(source, &name),
    };
    Previous {
        source: entry.source,
        name,
        data,
    }
}

fn task_error(error: windows::core::Error) -> io::Error {
    if error.code() == windows::Win32::Foundation::E_ACCESSDENIED {
        io::Error::from(io::ErrorKind::PermissionDenied)
    } else {
        io::Error::other(error.message())
    }
}

/// Changes one entry with the rights of the current process.
pub fn set_enabled(id: &str, enabled: bool) -> io::Result<()> {
    let entry = find(id).ok_or_else(|| io::Error::other("unknown entry"))?;
    if !entry.toggleable {
        return Err(io::Error::other(
            "this entry is protected or cannot be toggled",
        ));
    }
    match entry.source {
        Source::Task => tasks::set_enabled(&key(&entry), enabled).map_err(task_error),
        Source::Service => services::set_start_type(
            &key(&entry),
            if enabled {
                SERVICE_AUTO_START
            } else {
                SERVICE_DEMAND_START
            },
        ),
        _ => Startup::for_this_computer()
            .set_enabled(id, enabled)
            .map(|_| ()),
    }
}

/// Puts back exactly what `previous` holds, for an entry that still exists.
/// A restore request may come from anyone who can start the program, so it is held to the same
/// limits as a change: never a protected entry, and only values this program could have replaced.
pub fn restore_allowed(entry: &Entry, data: Option<&[u8]>) -> io::Result<()> {
    let value = match entry.source {
        Source::Task => data.is_some_and(|d| d.len() == 1 && d[0] <= 1),
        Source::Service => data
            .and_then(|d| <[u8; 4]>::try_from(d).ok())
            .map(u32::from_le_bytes)
            .is_some_and(|s| s == SERVICE_AUTO_START || s == SERVICE_DEMAND_START),
        _ => data.is_none_or(|d| d.len() <= 12),
    };
    if entry.protected || !entry.toggleable {
        return Err(io::Error::other("this entry is protected"));
    }
    if !value {
        return Err(io::Error::other("unexpected previous value"));
    }
    Ok(())
}

pub fn restore(previous: &Previous) -> io::Result<()> {
    let id = format!("{:?}|{}", previous.source, previous.name);
    let entry = find(&id).ok_or_else(|| io::Error::other("this entry no longer exists"))?;
    let data = previous.data.as_deref();
    restore_allowed(&entry, data)?;
    match entry.source {
        Source::Task => {
            let on = data.and_then(|d| d.first()).is_some_and(|&b| b == 1);
            tasks::set_enabled(&previous.name, on).map_err(task_error)
        }
        Source::Service => {
            let start = data
                .and_then(|d| <[u8; 4]>::try_from(d).ok())
                .map(u32::from_le_bytes)
                .ok_or_else(|| io::Error::other("no previous start type"))?;
            services::set_start_type(&previous.name, start)
        }
        _ => Startup::for_this_computer().restore(previous),
    }
}
