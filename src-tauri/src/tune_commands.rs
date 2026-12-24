//! Privacy, services and profiles. The window sends values of the closed `Change` list, and each
//! one is validated here, and again by the elevated copy, before anything is written.
use std::io;
use std::path::PathBuf;

use nitido_core::elevate::{self, Request};
use nitido_core::history::{History, Operation};
use nitido_core::power::{self, Scheme};
use nitido_core::privacy::{self, Hive, Registry};
use nitido_core::profiles::{self, Profile};
use nitido_core::rules::Text;
use nitido_core::services::{self, Service};
use nitido_core::snapshot::{self, Difference, Snapshot};
use nitido_core::tune::{Change, Undo};
use serde::Serialize;

use crate::commands::{blocking, lock, text, Shared};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyItem {
    id: String,
    category: String,
    name: Text,
    applied: Text,
    normal: Text,
    description: Text,
    affects: Text,
    effect: Text,
    source: Text,
    risk: String,
    restart: bool,
    compatible: bool,
    needs_admin: bool,
    /// `None` when the current value could not be read.
    private: Option<bool>,
    /// What applying writes, for the user to check.
    method: Vec<String>,
}

#[tauri::command]
pub async fn list_privacy() -> Result<Vec<PrivacyItem>, String> {
    blocking(|| {
        let build = privacy::windows_version().0;
        Ok(privacy::settings()
            .into_iter()
            .map(|s| PrivacyItem {
                compatible: s.compatible(build),
                needs_admin: s.needs_admin(),
                private: s.is_private(&Registry).ok(),
                method: s
                    .values
                    .iter()
                    .map(|v| {
                        let hive = if v.hive == Hive::User { "HKCU" } else { "HKLM" };
                        let data = serde_json::to_string(&v.private).unwrap_or_default();
                        format!(r"{hive}\{} → {} = {data}", v.key, v.name)
                    })
                    .collect(),
                id: s.id,
                category: s.category,
                name: s.name,
                applied: s.applied,
                normal: s.normal,
                description: s.description,
                affects: s.affects,
                effect: s.effect,
                source: s.source,
                risk: s.risk,
                restart: s.restart,
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn list_services() -> Result<Vec<Service>, String> {
    blocking(|| Ok(services::catalog())).await
}

#[tauri::command]
pub async fn power_schemes() -> Result<Vec<Scheme>, String> {
    blocking(|| Ok(power::schemes())).await
}

#[derive(Serialize)]
pub struct Outcome {
    change: Change,
    ok: bool,
    error: Option<String>,
}

/// Readable name kept in the history.
fn label(change: &Change) -> String {
    match change {
        Change::Privacy { id, private } => privacy::find(id).map_or_else(
            || id.clone(),
            |s| {
                let state = if *private { s.applied } else { s.normal };
                format!("{}: {}", s.name.es, state.es)
            },
        ),
        Change::Service { name, .. } => name.clone(),
        Change::Power { scheme } => power::schemes()
            .into_iter()
            .find(|s| &s.id == scheme)
            .map_or_else(|| scheme.clone(), |s| s.name),
    }
}

fn operation(change: &Change, undo: &Undo) -> Result<Operation, String> {
    Ok(Operation {
        kind: change.kind().into(),
        // One power plan is active at a time, so all its changes share a target.
        target: match change {
            Change::Power { .. } => "power".into(),
            other => other.target().into(),
        },
        detail: label(change),
        reversible: true,
        previous: Some(serde_json::to_string(undo).map_err(text)?),
        ..Default::default()
    })
}

/// Applies what was previewed. Changes needing administrator rights share one UAC prompt, and only
/// what Windows reports as changed afterwards is recorded.
#[tauri::command]
pub async fn apply_changes(
    state: Shared<'_>,
    changes: Vec<Change>,
) -> Result<Vec<Outcome>, String> {
    if changes.len() > 100 {
        return Err("too many changes".into());
    }
    let state = state.inner().clone();
    blocking(move || {
        let mut outcomes = Vec::new();
        let mut waiting = Vec::new();
        let mut elevated = Vec::new();
        for change in changes {
            if change.is_done() {
                outcomes.push(Outcome {
                    change,
                    ok: true,
                    error: None,
                });
                continue;
            }
            match change.validate().and_then(|()| change.capture()) {
                Err(error) => outcomes.push(Outcome {
                    change,
                    ok: false,
                    error: Some(text(error)),
                }),
                Ok(undo) => {
                    let error = if change.needs_admin() {
                        elevated.push(change.clone());
                        None
                    } else {
                        change.apply().err().map(text)
                    };
                    waiting.push((change, undo, error));
                }
            }
        }
        let refused = if elevated.is_empty() {
            None
        } else {
            elevate::run(&Request::Apply(elevated)).err().map(text)
        };
        for (change, undo, error) in waiting {
            let ok = change.is_done();
            if ok {
                lock(&state.history)?
                    .add(&operation(&change, &undo)?)
                    .map_err(text)?;
            }
            let error = (!ok).then(|| {
                error
                    .or_else(|| refused.clone())
                    .unwrap_or_else(|| "the change could not be verified".into())
            });
            outcomes.push(Outcome { change, ok, error });
        }
        Ok(outcomes)
    })
    .await
}

pub(crate) fn revert_change(history: &History, id: i64, json: &str) -> Result<(), String> {
    let undo: Undo = serde_json::from_str(json).map_err(text)?;
    if undo.needs_admin() {
        elevate::run(&Request::Undo(undo)).map_err(text)?;
    } else {
        undo.apply().map_err(text)?;
    }
    history.mark_reverted(id).map_err(text)
}

#[derive(Serialize)]
pub struct Changes {
    /// When the reference was taken; `None` if there is none yet.
    taken: Option<u64>,
    differences: Vec<Difference>,
}

fn reference_file(data: &std::path::Path) -> PathBuf {
    data.join("reference.json")
}

#[tauri::command]
pub async fn changes(state: Shared<'_>) -> Result<Changes, String> {
    let file = reference_file(&state.data);
    blocking(move || {
        let saved = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice::<Snapshot>(&bytes).map_err(text)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Changes {
                    taken: None,
                    differences: Vec::new(),
                })
            }
            Err(error) => return Err(text(error)),
        };
        Ok(Changes {
            taken: Some(saved.taken),
            differences: snapshot::compare(&saved.items, &snapshot::capture()),
        })
    })
    .await
}

/// Takes the present state as the reference for later comparisons.
#[tauri::command]
pub async fn save_reference(state: Shared<'_>) -> Result<(), String> {
    let file = reference_file(&state.data);
    blocking(move || {
        let taken = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(text)?
            .as_secs();
        let picture = Snapshot {
            taken,
            items: snapshot::capture(),
        };
        std::fs::write(&file, serde_json::to_vec(&picture).map_err(text)?).map_err(text)
    })
    .await
}

fn custom_file(data: &std::path::Path) -> PathBuf {
    data.join("profiles.json")
}

fn custom(path: &std::path::Path) -> Result<Vec<Profile>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(text(error)),
    }
}

#[derive(Serialize)]
pub struct ProfileView {
    profile: Profile,
    custom: bool,
    /// Changes that apply here and are not in place yet.
    pending: Vec<Change>,
}

#[tauri::command]
pub async fn list_profiles(state: Shared<'_>) -> Result<Vec<ProfileView>, String> {
    let file = custom_file(&state.data);
    blocking(move || {
        let built_in = profiles::built_in().into_iter().map(|p| (p, false));
        let own = custom(&file)?.into_iter().map(|p| (p, true));
        Ok(built_in
            .chain(own)
            .map(|(profile, custom)| ProfileView {
                pending: profiles::pending(&profile),
                profile,
                custom,
            })
            .collect())
    })
    .await
}

/// Saves a new or imported profile under a name of its own.
#[tauri::command]
pub async fn save_profile(state: Shared<'_>, mut profile: Profile) -> Result<(), String> {
    let file = custom_file(&state.data);
    blocking(move || {
        profile.id = format!("custom:{}", profile.name.es.trim().to_lowercase());
        profile.id.truncate(60);
        profiles::check(&profile)?;
        let mut all = custom(&file)?;
        all.retain(|p| p.id != profile.id);
        if all.len() >= 50 {
            return Err("too many profiles".into());
        }
        all.push(profile);
        std::fs::write(&file, serde_json::to_vec_pretty(&all).map_err(text)?).map_err(text)
    })
    .await
}

#[tauri::command]
pub async fn delete_profile(state: Shared<'_>, id: String) -> Result<(), String> {
    let file = custom_file(&state.data);
    blocking(move || {
        let mut all = custom(&file)?;
        all.retain(|p| p.id != id);
        std::fs::write(&file, serde_json::to_vec_pretty(&all).map_err(text)?).map_err(text)
    })
    .await
}
