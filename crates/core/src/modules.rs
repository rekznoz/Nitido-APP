//! Settings of the optional launcher and keyboard modules. Both are off until the user turns them
//! on; only then does the program stay in the background.
use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::hotkeys::{self, Action, Binding};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// Application ids in the order chosen by dragging.
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub favorites: Vec<String>,
    /// Application id to folder name.
    pub folders: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Launcher {
    pub enabled: bool,
    pub hotkey: String,
    pub columns: u8,
    pub rows: u8,
    pub icon_size: u8,
    pub labels: bool,
    /// "dark", "light", "blue", "green" or "purple".
    pub background: String,
    pub layout: Layout,
}

impl Default for Launcher {
    fn default() -> Self {
        Launcher {
            enabled: false,
            hotkey: "Ctrl+Alt+Home".into(),
            columns: 7,
            rows: 5,
            icon_size: 64,
            labels: true,
            background: "dark".into(),
            layout: Layout::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Keyboard {
    pub enabled: bool,
    pub profiles: Vec<Profile>,
    pub active: usize,
    /// Executable names in front of which the shortcuts are released.
    pub excluded: Vec<String>,
}

impl Default for Keyboard {
    fn default() -> Self {
        Keyboard {
            enabled: false,
            profiles: vec![Profile {
                name: "General".into(),
                bindings: Vec::new(),
            }],
            active: 0,
            excluded: Vec::new(),
        }
    }
}

impl Launcher {
    pub fn check(&self) -> Result<(), String> {
        let sizes = (3..=12).contains(&self.columns)
            && (2..=10).contains(&self.rows)
            && (32..=128).contains(&self.icon_size);
        if !sizes {
            return Err("size out of range".into());
        }
        if hotkeys::parse(&self.hotkey).is_none() {
            return Err(format!("invalid shortcut: {}", self.hotkey));
        }
        let layout = &self.layout;
        if layout.order.len() > 3000 || layout.hidden.len() > 3000 || layout.folders.len() > 3000 {
            return Err("too many entries".into());
        }
        Ok(())
    }
}

impl Keyboard {
    pub fn check(&self) -> Result<(), String> {
        if self.profiles.is_empty()
            || self.profiles.len() > 10
            || self.active >= self.profiles.len()
        {
            return Err("invalid profiles".into());
        }
        for profile in &self.profiles {
            if profile.name.trim().is_empty() || profile.bindings.len() > 50 {
                return Err("invalid profile".into());
            }
            let mut used = Vec::new();
            for binding in &profile.bindings {
                let parsed = hotkeys::parse(&binding.keys)
                    .ok_or_else(|| format!("invalid shortcut: {}", binding.keys))?;
                if used.contains(&parsed) {
                    return Err(format!("repeated shortcut: {}", binding.keys));
                }
                used.push(parsed);
            }
        }
        if self.excluded.len() > 50 {
            return Err("too many exclusions".into());
        }
        Ok(())
    }
}

/// What has to be registered now.
pub fn bindings(launcher: &Launcher, keyboard: &Keyboard) -> Vec<Binding> {
    let mut result = Vec::new();
    if launcher.enabled {
        result.push(Binding {
            keys: launcher.hotkey.clone(),
            action: Action::Launcher,
        });
    }
    if keyboard.enabled {
        if let Some(profile) = keyboard.profiles.get(keyboard.active) {
            result.extend(profile.bindings.clone());
        }
    }
    result
}

/// A missing or damaged file gives the defaults, with everything off.
pub fn load<T: Default + for<'a> Deserialize<'a>>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    std::fs::write(path, serde_json::to_vec_pretty(value)?)
}
