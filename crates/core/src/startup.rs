//! Run keys, startup folders and Store app startup tasks, toggled through the switches Task
//! Manager uses (StartupApproved and the package's task state).
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
const RUN_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const PROTECTED: [&str; 1] = ["SecurityHealth"];
const STORE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    UserRun,
    UserRunOnce,
    MachineRun,
    MachineRunOnce,
    MachineRun32,
    UserFolder,
    CommonFolder,
    /// A startup task declared by a Store (MSIX) application.
    StoreTask,
    /// A scheduled task outside Windows' own folder.
    Task,
    /// A service that is not part of Windows.
    Service,
}

impl Source {
    pub fn machine_wide(self) -> bool {
        matches!(
            self,
            Self::MachineRun
                | Self::MachineRunOnce
                | Self::MachineRun32
                | Self::CommonFolder
                | Self::Service
        )
    }

    /// The StartupApproved subkey; `None` for RunOnce, which Windows offers no switch for.
    fn approval(self) -> Option<&'static str> {
        match self {
            Self::UserRun | Self::MachineRun => Some("Run"),
            Self::MachineRun32 => Some("Run32"),
            Self::UserFolder | Self::CommonFolder => Some("StartupFolder"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: Source,
    pub enabled: bool,
    pub requires_admin: bool,
    pub protected: bool,
    pub toggleable: bool,
    pub publisher: Option<String>,
    /// The program it starts no longer exists.
    pub missing: bool,
    pub class: Class,
    /// A scheduled task that runs on a timetable rather than at boot or logon.
    pub scheduled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    /// Security, audio or driver software: protected.
    Essential,
    /// Updaters and launchers that work fine when opened by hand.
    Optional,
    #[default]
    Unknown,
}

impl Entry {
    pub fn new(source: Source, key: &str, name: String, command: String, enabled: bool) -> Self {
        Self {
            id: format!("{source:?}|{key}"),
            name,
            command,
            source,
            enabled,
            requires_admin: source.machine_wide(),
            protected: false,
            toggleable: true,
            publisher: None,
            missing: false,
            class: Class::Unknown,
            scheduled: false,
        }
    }
}

/// What was stored before a change, enough to put it back exactly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Previous {
    pub source: Source,
    pub name: String,
    pub data: Option<Vec<u8>>,
}

pub struct Startup {
    user: RegKey,
    machine: RegKey,
    user_folder: Option<PathBuf>,
    common_folder: Option<PathBuf>,
}

impl Startup {
    pub fn new(
        user: RegKey,
        machine: RegKey,
        user_folder: Option<PathBuf>,
        common_folder: Option<PathBuf>,
    ) -> Self {
        Self {
            user,
            machine,
            user_folder,
            common_folder,
        }
    }

    pub fn for_this_computer() -> Self {
        let tail = r"Microsoft\Windows\Start Menu\Programs\StartUp";
        Self::new(
            RegKey::predef(HKEY_CURRENT_USER),
            RegKey::predef(HKEY_LOCAL_MACHINE),
            dirs::data_dir().map(|d| d.join(tail)),
            std::env::var_os("ProgramData").map(|d| PathBuf::from(d).join(tail)),
        )
    }

    fn root(&self, source: Source) -> &RegKey {
        if source.machine_wide() {
            &self.machine
        } else {
            &self.user
        }
    }

    fn approval_data(&self, source: Source, name: &str) -> Option<Vec<u8>> {
        let path = format!(r"{APPROVED}\{}", source.approval()?);
        let key = self
            .root(source)
            .open_subkey_with_flags(path, KEY_READ)
            .ok()?;
        key.get_raw_value(name).ok().map(|v| v.bytes.to_vec())
    }

    fn entry(&self, source: Source, name: String, command: String) -> Entry {
        // An even first byte, or no value at all, means enabled.
        let enabled = self
            .approval_data(source, &name)
            .and_then(|d| d.first().copied())
            .is_none_or(|b| b & 1 == 0);
        let protected = PROTECTED.iter().any(|p| p.eq_ignore_ascii_case(&name));
        let toggleable = source.approval().is_some() && !protected;
        Entry {
            protected,
            toggleable,
            ..Entry::new(source, &name.clone(), name, command, enabled)
        }
    }

    fn store_state(&self, key: &str) -> Option<u32> {
        let task = self
            .user
            .open_subkey_with_flags(format!(r"{STORE}\{key}"), KEY_READ)
            .ok()?;
        task.get_value("State").ok()
    }

    /// The registry name of a store entry is "PackageFamily\TaskId".
    fn store_entries(&self) -> Vec<Entry> {
        let Ok(root) = self.user.open_subkey_with_flags(STORE, KEY_READ) else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        for family in root.enum_keys().flatten() {
            let Ok(package) = root.open_subkey_with_flags(&family, KEY_READ) else {
                continue;
            };
            for task in package.enum_keys().flatten() {
                let key = format!(r"{family}\{task}");
                let Some(state) = self.store_state(&key) else {
                    continue;
                };
                // 0 never enabled, 1 disabled by the user, 2 enabled, 3 and 4 set by policy.
                let mut entry = Entry::new(
                    Source::StoreTask,
                    &key,
                    family.split('_').next().unwrap_or(&family).to_string(),
                    key.clone(),
                    state == 2 || state == 4,
                );
                entry.toggleable = state <= 2;
                entries.push(entry);
            }
        }
        entries
    }

    pub fn list(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        for (source, path) in [
            (Source::UserRun, RUN),
            (Source::UserRunOnce, RUN_ONCE),
            (Source::MachineRun, RUN),
            (Source::MachineRunOnce, RUN_ONCE),
            (Source::MachineRun32, RUN_32),
        ] {
            let Ok(key) = self.root(source).open_subkey_with_flags(path, KEY_READ) else {
                continue;
            };
            for (name, value) in key.enum_values().flatten() {
                if !name.is_empty() {
                    entries.push(self.entry(source, name, value.to_string()));
                }
            }
        }
        for (source, folder) in [
            (Source::UserFolder, &self.user_folder),
            (Source::CommonFolder, &self.common_folder),
        ] {
            let Some(Ok(files)) = folder.as_ref().map(std::fs::read_dir) else {
                continue;
            };
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if !name.eq_ignore_ascii_case("desktop.ini") {
                    entries.push(self.entry(source, name, file.path().display().to_string()));
                }
            }
        }
        entries.extend(self.store_entries());
        entries.sort_by_key(|e| e.name.to_lowercase());
        entries
    }

    /// What is stored now for an entry: the value a change would overwrite.
    pub fn stored(&self, source: Source, name: &str) -> Option<Vec<u8>> {
        match source {
            Source::StoreTask => self.store_state(name).map(|s| s.to_le_bytes().to_vec()),
            _ => self.approval_data(source, name),
        }
    }

    fn write(&self, source: Source, name: &str, data: Option<&[u8]>) -> io::Result<()> {
        if source == Source::StoreTask {
            // Only an existing task's state is written; nothing is created.
            let state = data
                .and_then(|d| <[u8; 4]>::try_from(d).ok())
                .map(u32::from_le_bytes)
                .filter(|&s| s <= 2 && self.store_state(name).is_some())
                .ok_or_else(|| io::Error::other("invalid startup task state"))?;
            return self
                .user
                .open_subkey_with_flags(format!(r"{STORE}\{name}"), KEY_READ | KEY_WRITE)?
                .set_value("State", &state);
        }
        let subkey = source
            .approval()
            .ok_or_else(|| io::Error::other("this entry cannot be toggled"))?;
        let path = format!(r"{APPROVED}\{subkey}");
        let (key, _) = self
            .root(source)
            .create_subkey_with_flags(path, KEY_READ | KEY_WRITE)?;
        match data {
            Some(bytes) => key.set_raw_value(
                name,
                &RegValue {
                    bytes: bytes.to_vec().into(),
                    vtype: RegType::REG_BINARY,
                },
            ),
            None => match key.delete_value(name) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }

    /// Changes the state of a listed entry, verifies it and returns what was there before.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> io::Result<(Entry, Previous)> {
        let entry = self
            .list()
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| io::Error::other("unknown entry"))?;
        if !entry.toggleable {
            return Err(io::Error::other(
                "this entry is protected or cannot be toggled",
            ));
        }
        // The name that identifies the entry in the registry is the part after the source.
        let name = entry.id.split_once('|').map_or("", |(_, k)| k).to_string();
        let previous = Previous {
            source: entry.source,
            data: self.stored(entry.source, &name),
            name,
        };

        let data = if entry.source == Source::StoreTask {
            (if enabled { 2u32 } else { 1 }).to_le_bytes().to_vec()
        } else {
            // 12 bytes: state flag followed by the time it was disabled (FILETIME).
            let mut data = [0u8; 12];
            data[0] = if enabled { 2 } else { 3 };
            if !enabled {
                let since_unix = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
                let filetime = 116_444_736_000_000_000 + (since_unix.as_nanos() / 100) as u64;
                data[4..].copy_from_slice(&filetime.to_le_bytes());
            }
            data.to_vec()
        };
        self.write(entry.source, &previous.name, Some(&data))?;

        if self.stored(entry.source, &previous.name).as_deref() != Some(&data[..]) {
            return Err(io::Error::other("the change could not be verified"));
        }
        Ok((entry, previous))
    }

    pub fn restore(&self, previous: &Previous) -> io::Result<()> {
        self.write(previous.source, &previous.name, previous.data.as_deref())?;
        if self.stored(previous.source, &previous.name) != previous.data {
            return Err(io::Error::other("the restore could not be verified"));
        }
        Ok(())
    }
}
