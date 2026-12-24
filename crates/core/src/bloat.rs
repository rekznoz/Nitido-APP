//! Which installed applications are usually unnecessary, from a reviewed list only.
use serde::{Deserialize, Serialize};

use crate::rules::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Conservative,
    Balanced,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Store,
    Classic,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    #[serde(rename = "match")]
    pub pattern: String,
    pub kind: Kind,
    pub category: String,
    pub level: Level,
    pub info: Text,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    #[serde(rename = "match")]
    pub pattern: String,
    pub info: Text,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub app: Vec<Candidate>,
    pub keep: Vec<Keep>,
}

/// What the list says about one application.
#[derive(Debug, Clone, Serialize)]
pub struct Advice {
    /// `None` for a tool that should stay.
    pub level: Option<Level>,
    pub category: String,
    pub info: Text,
}

pub fn built_in() -> Catalog {
    // Embedded at compile time; a test guarantees it parses.
    toml::from_str(include_str!("../rules/bloat.toml")).expect("built-in catalog is valid")
}

fn starts(name: &str, pattern: &str) -> bool {
    name.to_lowercase().starts_with(&pattern.to_lowercase())
}

impl Catalog {
    /// `package` is the package name of a Store app; `name` the displayed one.
    pub fn advise(&self, store: bool, package: &str, name: &str) -> Option<Advice> {
        if let Some(keep) = self.keep.iter().find(|k| starts(name, &k.pattern)) {
            return Some(Advice {
                level: None,
                category: "keep".into(),
                info: keep.info.clone(),
            });
        }
        let kind = if store { Kind::Store } else { Kind::Classic };
        let subject = if store { package } else { name };
        self.app
            .iter()
            .find(|c| c.kind == kind && starts(subject, &c.pattern))
            .map(|c| Advice {
                level: Some(c.level),
                category: c.category.clone(),
                info: c.info.clone(),
            })
    }
}
