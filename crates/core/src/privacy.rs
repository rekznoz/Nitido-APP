//! Privacy settings as declarative registry values: detect, apply and put back exactly what was there.
use std::io;

use serde::{Deserialize, Serialize};
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_SZ,
};
use winreg::RegKey;

use crate::rules::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Hive {
    User,
    Machine,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Data {
    Number(u32),
    Text(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    pub hive: Hive,
    pub key: String,
    pub name: String,
    pub private: Data,
    /// What turning the setting off writes; without it the value is removed.
    pub default: Option<Data>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub id: String,
    pub category: String,
    pub risk: String,
    pub restart: bool,
    pub min_build: Option<u32>,
    pub max_build: Option<u32>,
    pub name: Text,
    /// What the feature is called once the setting is applied, and as Windows ships it.
    pub applied: Text,
    pub normal: Text,
    pub description: Text,
    pub affects: Text,
    pub effect: Text,
    pub source: Text,
    pub values: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    setting: Vec<Setting>,
}

/// Where values live. The registry in the program, memory in the tests.
pub trait Store {
    fn read(&self, value: &Value) -> io::Result<Option<Data>>;
    /// `None` removes the value.
    fn write(&self, value: &Value, data: Option<&Data>) -> io::Result<()>;
}

pub struct Registry;

fn hive(value: &Value) -> RegKey {
    RegKey::predef(match value.hive {
        Hive::User => HKEY_CURRENT_USER,
        Hive::Machine => HKEY_LOCAL_MACHINE,
    })
}

impl Store for Registry {
    fn read(&self, value: &Value) -> io::Result<Option<Data>> {
        let raw = hive(value)
            .open_subkey_with_flags(&value.key, KEY_QUERY_VALUE)
            .and_then(|key| key.get_raw_value(&value.name));
        match raw {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
            Ok(raw) if raw.vtype == REG_DWORD && raw.bytes.len() == 4 => {
                let mut bytes = [0; 4];
                bytes.copy_from_slice(&raw.bytes);
                Ok(Some(Data::Number(u32::from_le_bytes(bytes))))
            }
            Ok(raw) if raw.vtype == REG_SZ => hive(value)
                .open_subkey_with_flags(&value.key, KEY_QUERY_VALUE)?
                .get_value(&value.name)
                .map(|text| Some(Data::Text(text))),
            // Something we could not put back exactly: better not to touch it.
            Ok(_) => Err(io::Error::other("the value has an unexpected type")),
        }
    }

    fn write(&self, value: &Value, data: Option<&Data>) -> io::Result<()> {
        match data {
            Some(data) => {
                let (key, _) = hive(value).create_subkey(&value.key)?;
                match data {
                    Data::Number(number) => key.set_value(&value.name, number),
                    Data::Text(text) => key.set_value(&value.name, text),
                }
            }
            None => match hive(value)
                .open_subkey_with_flags(&value.key, KEY_SET_VALUE)
                .and_then(|key| key.delete_value(&value.name))
            {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            },
        }
    }
}

pub fn settings() -> Vec<Setting> {
    // Embedded at compile time; a test guarantees they parse. Appearance rules share the engine;
    // their categories start with "look-".
    [
        include_str!("../rules/privacy.toml"),
        include_str!("../rules/personalize.toml"),
    ]
    .into_iter()
    .flat_map(|text| {
        toml::from_str::<File>(text)
            .expect("built-in rules are valid")
            .setting
    })
    .collect()
}

pub fn find(id: &str) -> Option<Setting> {
    settings().into_iter().find(|s| s.id == id)
}

/// Features of the desktop editions that Windows Server does not ship.
const CLIENT_ONLY: [&str; 10] = [
    "start-suggestions",
    "lockscreen-ads",
    "promoted-apps",
    "widgets",
    "news-interests",
    "sync-settings",
    "spotlight",
    "copilot",
    "recall",
    "click-to-do",
];

impl Setting {
    pub fn compatible(&self, build: u32) -> bool {
        self.compatible_on(build, crate::system::is_server())
    }

    pub fn compatible_on(&self, build: u32, server: bool) -> bool {
        !(server && CLIENT_ONLY.contains(&self.id.as_str()))
            && self.min_build.is_none_or(|min| build >= min)
            && self.max_build.is_none_or(|max| build <= max)
    }

    pub fn needs_admin(&self) -> bool {
        self.values.iter().any(|v| v.hive == Hive::Machine)
    }

    pub fn current(&self, store: &impl Store) -> io::Result<Vec<Option<Data>>> {
        self.values.iter().map(|v| store.read(v)).collect()
    }

    /// Every value already holds what applying would write.
    pub fn is_private(&self, store: &impl Store) -> io::Result<bool> {
        Ok(self
            .current(store)?
            .iter()
            .zip(&self.values)
            .all(|(now, value)| now.as_ref() == Some(&value.private)))
    }

    /// Nothing differs from what turning the setting off leaves.
    pub fn is_default(&self, store: &impl Store) -> io::Result<bool> {
        Ok(self
            .current(store)?
            .iter()
            .zip(&self.values)
            .all(|(now, value)| now.is_none() || *now == value.default))
    }

    /// Writes the private values, or Windows' defaults when turning it off.
    pub fn apply(&self, store: &impl Store, private: bool) -> io::Result<()> {
        self.values.iter().try_for_each(|v| {
            let data = if private {
                Some(&v.private)
            } else {
                v.default.as_ref()
            };
            store.write(v, data)
        })
    }

    /// Puts back what `current` returned before a change. Only this rule's own values are written.
    pub fn restore(&self, store: &impl Store, previous: &[Option<Data>]) -> io::Result<()> {
        let fits = previous.len() == self.values.len()
            && previous.iter().zip(&self.values).all(|(old, value)| {
                old.as_ref().is_none_or(|old| {
                    std::mem::discriminant(old) == std::mem::discriminant(&value.private)
                })
            });
        if !fits {
            return Err(io::Error::other(
                "the saved state does not match the setting",
            ));
        }
        self.values
            .iter()
            .zip(previous)
            .try_for_each(|(v, old)| store.write(v, old.as_ref()))
    }
}

/// Windows build number and edition.
pub fn windows_version() -> (u32, String) {
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_QUERY_VALUE,
    );
    let text = |name: &str| {
        key.as_ref()
            .ok()
            .and_then(|k| k.get_value::<String, _>(name).ok())
            .unwrap_or_default()
    };
    (text("CurrentBuild").parse().unwrap_or(0), text("EditionID"))
}
