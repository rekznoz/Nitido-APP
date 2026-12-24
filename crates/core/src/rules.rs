//! Declarative cleanup rules. A rule describes files; it cannot run code.
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    #[default]
    Low,
    Medium,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Local,
    Roaming,
    ProgramData,
    Windows,
    Profile,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Text {
    pub es: String,
    pub en: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Root {
    pub base: Base,
    pub path: String,
    /// Chromium layout: apply `leaves` to "Default" and "Profile N".
    #[serde(default)]
    pub profiles: bool,
    /// Apply `leaves` to every child folder.
    #[serde(default)]
    pub each_child: bool,
    #[serde(default)]
    pub leaves: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub category: String,
    pub name: Text,
    pub info: Text,
    pub source: String,
    #[serde(default)]
    pub risk: Risk,
    #[serde(default)]
    pub requires_admin: bool,
    #[serde(default = "yes")]
    pub default: bool,
    #[serde(default = "yes")]
    pub recursive: bool,
    #[serde(default)]
    pub min_age_hours: u64,
    #[serde(default)]
    pub prefixes: Vec<String>,
    #[serde(default)]
    pub suffix: String,
    #[serde(default)]
    pub blocking: Vec<String>,
    pub roots: Vec<Root>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    rule: Vec<Rule>,
}

/// The base folders of this computer; tests substitute temporary ones.
pub struct Bases {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub program_data: PathBuf,
    pub windows: PathBuf,
    pub profile: PathBuf,
}

impl Bases {
    pub fn for_this_computer() -> Option<Self> {
        Some(Self {
            local: dirs::data_local_dir()?,
            roaming: dirs::data_dir()?,
            program_data: std::env::var_os("ProgramData")?.into(),
            windows: crate::folders::windows(),
            profile: dirs::home_dir()?,
        })
    }
}

fn is_plain_relative(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

pub fn parse(source: &str) -> Result<Vec<Rule>, String> {
    let rules = toml::from_str::<File>(source)
        .map_err(|e| e.to_string())?
        .rule;
    let mut ids = std::collections::HashSet::new();
    for rule in &rules {
        if !ids.insert(rule.id.as_str()) {
            return Err(format!("duplicate rule {}", rule.id));
        }
        for root in &rule.roots {
            if !is_plain_relative(&root.path) || !root.leaves.iter().all(|l| is_plain_relative(l)) {
                return Err(format!("unsafe path in rule {}", rule.id));
            }
        }
    }
    Ok(rules)
}

pub fn built_in() -> Vec<Rule> {
    // Embedded at compile time, so it cannot be edited on disk; a test guarantees it parses.
    parse(include_str!("../rules/cleanup.toml")).expect("built-in rules are valid")
}

impl Rule {
    /// The folders this rule covers that exist on this computer.
    pub fn folders(&self, bases: &Bases) -> Vec<PathBuf> {
        let mut result = Vec::new();
        for root in &self.roots {
            let base = match root.base {
                Base::Local => &bases.local,
                Base::Roaming => &bases.roaming,
                Base::ProgramData => &bases.program_data,
                Base::Windows => &bases.windows,
                Base::Profile => &bases.profile,
            };
            let path = root
                .path
                .split('/')
                .fold(base.clone(), |p, part| p.join(part));
            if !root.profiles && !root.each_child {
                result.push(path);
                continue;
            }
            let Ok(children) = std::fs::read_dir(&path) else {
                continue;
            };
            for child in children.flatten() {
                let name = child.file_name().to_string_lossy().into_owned();
                if root.profiles && name != "Default" && !name.starts_with("Profile ") {
                    continue;
                }
                result.extend(root.leaves.iter().map(|leaf| child.path().join(leaf)));
            }
        }
        result.retain(|p| p.is_dir());
        result
    }
}
