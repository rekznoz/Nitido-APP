use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Es,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub refresh_seconds: u8,
    /// Notices about full drives and damaged disks; off unless asked for.
    pub alerts: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            theme: Theme::default(),
            refresh_seconds: 2,
            alerts: false,
        }
    }
}

impl Settings {
    /// A missing or damaged file gives the defaults.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut settings = self.clone();
        settings.refresh_seconds = settings.refresh_seconds.clamp(1, 10);
        std::fs::write(path, serde_json::to_string_pretty(&settings)?)
    }
}

/// A file named `portable.txt` next to the executable keeps the data beside it.
pub fn data_folder(executable_folder: &Path) -> Option<PathBuf> {
    if executable_folder.join("portable.txt").is_file() {
        Some(executable_folder.join("data"))
    } else {
        dirs::data_local_dir().map(|d| d.join("Nitido2"))
    }
}
