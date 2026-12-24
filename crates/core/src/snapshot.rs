//! "What changed": a reference picture of what starts, which services run how and how privacy is
//! set, compared with the present. Reading only; the single thing written is the picture itself.
use serde::{Deserialize, Serialize};

use crate::autostart;
use crate::privacy::{self, Registry};
use crate::rules::Text;
use crate::services;
use crate::startup::Source;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Startup,
    Service,
    Setting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub name: Text,
    /// A code, so that rewording a label never looks like a change.
    pub state: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Snapshot {
    /// Seconds since 1970.
    pub taken: u64,
    pub items: Vec<Item>,
}

/// `before` is `None` for something new, `after` for something that is gone.
#[derive(Debug, Serialize)]
pub struct Difference {
    pub kind: Kind,
    pub name: Text,
    pub before: Option<Text>,
    pub after: Option<Text>,
}

fn both(text: &str) -> Text {
    Text {
        es: text.into(),
        en: text.into(),
    }
}

fn label(item: &Item, settings: &[privacy::Setting]) -> Text {
    let pair = |es: &str, en: &str| Text {
        es: es.into(),
        en: en.into(),
    };
    match (item.kind, item.state.as_str()) {
        (Kind::Startup, "on") => pair("Se inicia", "Starts"),
        (Kind::Startup, _) => pair("No se inicia", "Does not start"),
        (Kind::Service, "2") => pair("Inicio automático", "Automatic start"),
        (Kind::Service, "3") => pair("Inicio manual", "Manual start"),
        (Kind::Service, "4") => pair("Deshabilitado", "Disabled"),
        (Kind::Service, other) => both(other),
        (Kind::Setting, state) => match settings.iter().find(|s| s.id == item.id) {
            Some(setting) if state == "applied" => setting.applied.clone(),
            Some(setting) => setting.normal.clone(),
            None => both(state),
        },
    }
}

/// What differs between two pictures. A kind that could not be read on either side is left out,
/// so a failed reading never looks like everything having been removed.
pub fn compare(before: &[Item], after: &[Item]) -> Vec<Difference> {
    let settings = privacy::settings();
    let read = |items: &[Item], kind| items.iter().any(|i| i.kind == kind);
    let comparable = |kind| read(before, kind) && read(after, kind);
    let find = |items: &'_ [Item], wanted: &Item| {
        items
            .iter()
            .find(|i| i.kind == wanted.kind && i.id == wanted.id)
            .cloned()
    };
    let changed = after.iter().filter_map(|now| {
        let old = find(before, now);
        if old.as_ref().is_some_and(|o| o.state == now.state) {
            return None;
        }
        Some(Difference {
            kind: now.kind,
            name: now.name.clone(),
            before: old.map(|o| label(&o, &settings)),
            after: Some(label(now, &settings)),
        })
    });
    let gone = before
        .iter()
        .filter(|old| find(after, old).is_none())
        .map(|old| Difference {
            kind: old.kind,
            name: old.name.clone(),
            before: Some(label(old, &settings)),
            after: None,
        });
    let mut all: Vec<Difference> = changed.chain(gone).filter(|d| comparable(d.kind)).collect();
    all.sort_by_key(|d| (d.kind, d.name.es.to_lowercase()));
    all
}

/// The present state of this computer.
pub fn capture() -> Vec<Item> {
    // Services have their own kind, with their start type rather than on or off.
    let startup = autostart::list()
        .into_iter()
        .filter(|e| e.source != Source::Service)
        .map(|e| Item {
            kind: Kind::Startup,
            id: e.id,
            name: both(&e.name),
            state: if e.enabled { "on" } else { "off" }.into(),
        });
    // Windows' own services come and go by themselves; those with a rule are the exception.
    let services = services::catalog()
        .into_iter()
        .filter(|s| s.third_party || s.rule.is_some())
        .map(|s| Item {
            kind: Kind::Service,
            id: s.name,
            name: both(&s.display),
            state: s.start.to_string(),
        });
    let build = privacy::windows_version().0;
    let settings = privacy::settings()
        .into_iter()
        .filter(|s| s.compatible(build))
        .filter_map(|s| {
            let applied = s.is_private(&Registry).ok()?;
            Some(Item {
                kind: Kind::Setting,
                state: if applied { "applied" } else { "normal" }.into(),
                id: s.id,
                name: s.name,
            })
        });
    startup.chain(services).chain(settings).collect()
}
