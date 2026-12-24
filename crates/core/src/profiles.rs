//! Named sets of changes. A profile holds only values of the closed `Change` list.
use serde::{Deserialize, Serialize};

use crate::rules::Text;
use crate::tune::Change;
use crate::{power, privacy, services};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub name: Text,
    pub info: Text,
    pub changes: Vec<Change>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    profile: Vec<Profile>,
}

pub fn built_in() -> Vec<Profile> {
    // Embedded at compile time; a test guarantees it parses.
    toml::from_str::<File>(include_str!("../rules/profiles.toml"))
        .expect("built-in profiles are valid")
        .profile
}

/// Checks a profile typed or imported by the user: known settings and sensible sizes only. Whether
/// each change is possible on this computer is checked again when it is applied.
pub fn check(profile: &Profile) -> Result<(), String> {
    let name = profile.name.es.trim();
    if name.is_empty() || name.chars().count() > 60 || profile.id.len() > 60 {
        return Err("invalid profile name".into());
    }
    if profile.changes.is_empty() || profile.changes.len() > 100 {
        return Err("a profile holds between 1 and 100 changes".into());
    }
    for change in &profile.changes {
        let known = match change {
            Change::Privacy { id, .. } => privacy::find(id).is_some(),
            Change::Service { name, start } => (2..=4).contains(start) && name.len() <= 256,
            Change::Power { scheme } => scheme.len() == 36,
        };
        if !known {
            return Err(format!("unknown change: {}", change.target()));
        }
    }
    Ok(())
}

/// The changes of a profile that apply to this computer and are not in place yet.
pub fn pending(profile: &Profile) -> Vec<Change> {
    let build = privacy::windows_version().0;
    let services = services::catalog();
    let schemes = power::schemes();
    profile
        .changes
        .iter()
        .filter(|change| match change {
            Change::Privacy { id, .. } => privacy::find(id).is_some_and(|s| s.compatible(build)),
            Change::Service { name, .. } => {
                services.iter().any(|s| &s.name == name && s.changeable)
            }
            Change::Power { scheme } => schemes.iter().any(|s| &s.id == scheme),
        })
        .filter(|change| !change.is_done())
        .cloned()
        .collect()
}
