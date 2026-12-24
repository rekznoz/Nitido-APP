//! The changes the privacy, services and profile pages can make: a closed list, each one captured
//! before it is applied so it can be put back.
use std::io;

use serde::{Deserialize, Serialize};

use crate::privacy::{self, Data, Registry};
use crate::{power, services};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    Privacy {
        id: String,
        private: bool,
    },
    /// 2 automatic, 3 manual, 4 disabled.
    Service {
        name: String,
        start: u32,
    },
    Power {
        scheme: String,
    },
}

/// The state a change overwrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Undo {
    Privacy {
        id: String,
        values: Vec<Option<Data>>,
    },
    Service {
        name: String,
        start: u32,
    },
    Power {
        scheme: String,
    },
}

fn unknown() -> io::Error {
    io::Error::other("unknown setting")
}

fn setting(id: &str) -> io::Result<privacy::Setting> {
    privacy::find(id).ok_or_else(unknown)
}

impl Change {
    pub fn kind(&self) -> &'static str {
        match self {
            Change::Privacy { .. } => "privacy",
            Change::Service { .. } => "service",
            Change::Power { .. } => "power",
        }
    }

    pub fn target(&self) -> &str {
        match self {
            Change::Privacy { id, .. } => id,
            Change::Service { name, .. } => name,
            Change::Power { scheme } => scheme,
        }
    }

    pub fn needs_admin(&self) -> bool {
        match self {
            Change::Privacy { id, .. } => setting(id).is_ok_and(|s| s.needs_admin()),
            Change::Service { .. } => true,
            Change::Power { .. } => false,
        }
    }

    /// Refuses anything this computer does not offer.
    pub fn validate(&self) -> io::Result<()> {
        let allowed = match self {
            Change::Privacy { id, .. } => setting(id)?.compatible(privacy::windows_version().0),
            Change::Service { name, start } => {
                (2..=4).contains(start) && services::changeable(name)
            }
            Change::Power { scheme } => power::schemes().iter().any(|s| &s.id == scheme),
        };
        allowed
            .then_some(())
            .ok_or_else(|| io::Error::other("this change is not available on this computer"))
    }

    pub fn is_done(&self) -> bool {
        match self {
            Change::Privacy { id, private } => setting(id)
                .and_then(|s| {
                    if *private {
                        s.is_private(&Registry)
                    } else {
                        s.is_default(&Registry)
                    }
                })
                .unwrap_or(false),
            Change::Service { name, start } => services::start_type(name) == Some(*start),
            Change::Power { scheme } => power::active().as_ref() == Some(scheme),
        }
    }

    pub fn capture(&self) -> io::Result<Undo> {
        Ok(match self {
            Change::Privacy { id, .. } => Undo::Privacy {
                id: id.clone(),
                values: setting(id)?.current(&Registry)?,
            },
            Change::Service { name, .. } => Undo::Service {
                name: name.clone(),
                start: services::start_type(name).ok_or_else(unknown)?,
            },
            Change::Power { .. } => Undo::Power {
                scheme: power::active().ok_or_else(unknown)?,
            },
        })
    }

    pub fn apply(&self) -> io::Result<()> {
        self.validate()?;
        match self {
            Change::Privacy { id, private } => setting(id)?.apply(&Registry, *private),
            Change::Service { name, start } => services::set_start_type(name, *start),
            Change::Power { scheme } => power::set_active(scheme),
        }
    }
}

impl Undo {
    pub fn needs_admin(&self) -> bool {
        match self {
            Undo::Privacy { id, .. } => setting(id).is_ok_and(|s| s.needs_admin()),
            Undo::Service { .. } => true,
            Undo::Power { .. } => false,
        }
    }

    pub fn apply(&self) -> io::Result<()> {
        match self {
            Undo::Privacy { id, values } => setting(id)?.restore(&Registry, values),
            Undo::Service { name, start } => {
                if !services::changeable(name) {
                    return Err(unknown());
                }
                services::set_start_type(name, *start)
            }
            Undo::Power { scheme } => power::set_active(scheme),
        }
    }
}
