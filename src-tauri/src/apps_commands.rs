//! Commands for startup entries and installed applications. The window picks them by id or number
//! from a list the backend produced.
use std::io;
use std::path::PathBuf;

use nitido_core::apps::{self, App, Origin};
use nitido_core::autostart;
use nitido_core::elevate::{self, Request};
use nitido_core::history::{History, Operation};
use nitido_core::residue::{self, Uninstalled};
use nitido_core::startup::{Entry, Previous};
use serde::Serialize;

use crate::commands::{blocking, lock, record, reveal, text, windows_folder, Busy, Shared};

#[derive(Default)]
pub struct Inventory {
    id: u64,
    apps: Vec<App>,
    /// Applications removed since the program started.
    removed: Vec<App>,
    leftovers: Vec<Leftover>,
}

#[tauri::command]
pub async fn list_startup() -> Result<Vec<Entry>, String> {
    blocking(|| Ok(autostart::list())).await
}

/// Runs `direct`, or the same change elevated when Windows requires administrator rights.
fn privileged(
    needs_admin: bool,
    direct: impl FnOnce() -> io::Result<()>,
    request: Request,
) -> Result<(), String> {
    if !needs_admin {
        match direct() {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {}
            other => return other.map_err(text),
        }
    }
    elevate::run(&request).map_err(text)
}

#[tauri::command]
pub async fn set_startup(state: Shared<'_>, id: String, enabled: bool) -> Result<(), String> {
    let state = state.inner().clone();
    blocking(move || {
        let entry = autostart::find(&id).ok_or("unknown entry")?;
        if !entry.toggleable {
            return Err("this entry is protected or cannot be toggled".into());
        }
        let previous = autostart::previous(&entry);
        let operation = Operation {
            kind: "startup".into(),
            target: entry.name.clone(),
            detail: if enabled { "enabled" } else { "disabled" }.into(),
            reversible: true,
            previous: Some(serde_json::to_string(&previous).map_err(text)?),
            ..Default::default()
        };
        privileged(
            entry.requires_admin,
            || autostart::set_enabled(&id, enabled),
            Request::SetStartup {
                id: id.clone(),
                enabled,
            },
        )?;
        if autostart::find(&id).is_none_or(|e| e.enabled != enabled) {
            return Err("the change could not be verified".into());
        }
        lock(&state.history)?
            .add(&operation)
            .map(|_| ())
            .map_err(text)
    })
    .await
}

pub(crate) fn revert_startup(history: &History, id: i64, json: &str) -> Result<(), String> {
    let previous: Previous = serde_json::from_str(json).map_err(text)?;
    privileged(
        previous.source.machine_wide(),
        || autostart::restore(&previous),
        Request::RestoreStartup(previous.clone()),
    )?;
    history.mark_reverted(id).map_err(text)
}

#[derive(Serialize)]
pub struct AppsView {
    id: u64,
    apps: Vec<App>,
}

#[tauri::command]
pub async fn list_apps(state: Shared<'_>) -> Result<AppsView, String> {
    let state = state.inner().clone();
    blocking(move || {
        let found = apps::list();
        let mut inventory = lock(&state.inventory)?;
        inventory.id += 1;
        inventory.apps = found.clone();
        Ok(AppsView {
            id: inventory.id,
            apps: found,
        })
    })
    .await
}

#[derive(Serialize)]
pub struct Outcome {
    name: String,
    /// "removed", "stillInstalled" or "failed".
    status: &'static str,
    error: Option<String>,
}

/// Uninstalls one after another, then checks what Windows still reports as installed.
#[tauri::command]
pub async fn uninstall_apps(
    state: Shared<'_>,
    list: u64,
    apps: Vec<usize>,
) -> Result<Vec<Outcome>, String> {
    let state = state.inner().clone();
    let busy = Busy::take(&state)?;
    blocking(move || {
        let _busy = busy;
        let chosen: Vec<App> = {
            let inventory = lock(&state.inventory)?;
            if inventory.id != list {
                return Err("the list has changed".into());
            }
            apps.iter()
                .filter_map(|&i| inventory.apps.get(i).cloned())
                .collect()
        };
        let mut outcomes = Vec::new();
        for app in chosen {
            let result = apps::uninstall(&app);
            // Some uninstallers hand over to another process and return at once.
            let removed = !apps::still_installed(&app);
            let (status, error) = match result {
                _ if removed => ("removed", None),
                Ok(()) => ("stillInstalled", None),
                Err(error) => ("failed", Some(text(error))),
            };
            if removed {
                record(
                    &state,
                    "uninstall",
                    &app.name,
                    app.family.as_deref().unwrap_or(""),
                    1,
                    app.size.unwrap_or(0),
                    0,
                )?;
                lock(&state.inventory)?.removed.push(app.clone());
            }
            outcomes.push(Outcome {
                name: app.name,
                status,
                error,
            });
        }
        Ok(outcomes)
    })
    .await
}

/// Registers a removed Store app again, or opens its Store page if its files are gone.
#[tauri::command]
pub async fn reinstall_app(state: Shared<'_>, operation: i64) -> Result<&'static str, String> {
    let state = state.inner().clone();
    blocking(move || {
        let family = lock(&state.history)?
            .get(operation)
            .map_err(text)?
            .filter(|o| o.kind == "uninstall" && !o.detail.is_empty())
            .map(|o| o.detail)
            .ok_or("this application cannot be reinstalled from here")?;
        if !family
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        {
            return Err("invalid package".into());
        }
        if apps::reinstall(&family).is_ok() {
            return Ok("registered");
        }
        std::process::Command::new(windows_folder()?.join("explorer.exe"))
            .arg(format!("ms-windows-store://pdp/?PFN={family}"))
            .spawn()
            .map_err(text)?;
        Ok("store")
    })
    .await
}

#[derive(Serialize, Clone)]
pub struct Leftover {
    name: String,
    folders: Vec<PathBuf>,
    keys: Vec<String>,
}

/// What the applications removed in this session may have left behind. Nothing is deleted.
#[tauri::command]
pub async fn app_leftovers(state: Shared<'_>) -> Result<Vec<Leftover>, String> {
    let state = state.inner().clone();
    blocking(move || {
        let remaining = apps::list();
        let others: Vec<PathBuf> = remaining
            .iter()
            .filter(|a| a.origin != Origin::Store)
            .filter_map(|a| a.location.as_ref().map(PathBuf::from))
            .collect();
        let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let mut inventory = lock(&state.inventory)?;
        let found: Vec<Leftover> = inventory
            .removed
            .iter()
            .filter(|a| a.origin != Origin::Store)
            .map(|app| {
                let gone = Uninstalled {
                    name: &app.name,
                    publisher: &app.publisher,
                    location: app.location.as_deref(),
                    others: &others,
                };
                Leftover {
                    name: app.name.clone(),
                    folders: residue::folders(&gone, &residue::bases()),
                    keys: residue::keys(&gone, &user),
                }
            })
            .filter(|l| !l.folders.is_empty() || !l.keys.is_empty())
            .collect();
        inventory.leftovers = found.clone();
        Ok(found)
    })
    .await
}

#[tauri::command]
pub fn reveal_leftover(state: Shared<'_>, app: usize, folder: usize) -> Result<(), String> {
    let path = lock(&state.inventory)?
        .leftovers
        .get(app)
        .and_then(|l| l.folders.get(folder).cloned())
        .ok_or("unknown folder")?;
    reveal(&path)
}

#[tauri::command]
pub async fn export_apps(state: Shared<'_>) -> Result<String, String> {
    let state = state.inner().clone();
    blocking(move || {
        let csv = apps::to_csv(&lock(&state.inventory)?.apps);
        crate::storage_commands::save_to_downloads("nitido-apps", &csv)
    })
    .await
}
