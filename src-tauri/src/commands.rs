//! IPC layer. The window sends identifiers, never paths to delete.
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use nitido_core::cleanup::{self, Report, Scan};
use nitido_core::connections::{self, Connection};
use nitido_core::history::{History, Operation};
use nitido_core::performance::{Performance, Sampler};
use nitido_core::processes::{self, Details, Priority, Processes, Row, TreeResult, Tuning};
use nitido_core::recycle::{self, Bin};
use nitido_core::rules::{self, Bases, Risk, Rule, Text};
use nitido_core::safety;
use nitido_core::settings::{self, Settings};
use nitido_core::system::{self, Metrics, Monitor, SystemInfo};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::apps_commands::Inventory;
use crate::storage_commands::{excluded, Stored};

pub(crate) type Shared<'a> = State<'a, Arc<AppState>>;

struct Session {
    id: u64,
    items: Vec<(Rule, Scan)>,
    bins: Vec<Bin>,
}

pub struct AppState {
    pub(crate) data: PathBuf,
    pub(crate) analysis: Mutex<Option<Stored>>,
    pub(crate) inventory: Mutex<Inventory>,
    pub(crate) history: Mutex<History>,
    monitor: Mutex<Monitor>,
    session: Mutex<Option<Session>>,
    // Created the first time their page is opened.
    sampler: Mutex<Option<Sampler>>,
    processes: Mutex<Option<Processes>>,
    pub(crate) next_id: AtomicU64,
    pub(crate) cancel: AtomicBool,
    busy: AtomicBool,
}

impl AppState {
    pub fn open() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(text)?;
        let folder = exe.parent().ok_or("no executable folder")?;
        let data = settings::data_folder(folder).ok_or("no data folder")?;
        std::fs::create_dir_all(&data).map_err(text)?;
        Ok(Self {
            history: Mutex::new(History::open(&data.join("history.db")).map_err(text)?),
            monitor: Mutex::new(Monitor::new()?),
            session: Mutex::new(None),
            analysis: Mutex::new(None),
            inventory: Mutex::new(Inventory::default()),
            sampler: Mutex::new(None),
            processes: Mutex::new(None),
            next_id: AtomicU64::new(1),
            cancel: AtomicBool::new(false),
            busy: AtomicBool::new(false),
            data,
        })
    }
}

pub(crate) fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    mutex
        .lock()
        .map_err(|_| "internal state is unavailable".to_string())
}

/// Allows one scan or cleanup at a time and releases the slot however the work ends.
pub(crate) struct Busy(Arc<AppState>);

impl Busy {
    pub(crate) fn take(state: &Arc<AppState>) -> Result<Self, String> {
        if state.busy.swap(true, Ordering::SeqCst) {
            return Err("another operation is running".into());
        }
        state.cancel.store(false, Ordering::SeqCst);
        Ok(Self(state.clone()))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::SeqCst);
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)?
}

#[tauri::command]
pub async fn system_info() -> Result<SystemInfo, String> {
    blocking(|| Ok(system::info())).await
}

#[tauri::command]
pub async fn metrics(state: Shared<'_>) -> Result<Metrics, String> {
    let state = state.inner().clone();
    blocking(move || Ok(lock(&state.monitor)?.read())).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleView {
    id: String,
    category: String,
    name: Text,
    info: Text,
    source: String,
    risk: Risk,
    selected_by_default: bool,
    needs_admin: bool,
    blocked_by: Option<String>,
    folders: Vec<String>,
    files: usize,
    bytes: u64,
}

#[derive(Serialize)]
pub struct ScanView {
    id: u64,
    rules: Vec<RuleView>,
    bins: Vec<Bin>,
}

#[derive(Serialize, Clone)]
struct Progress {
    done: usize,
    total: usize,
}

fn running() -> impl Fn(&str) -> bool + Sync {
    let names = system::running_names();
    move |name: &str| names.contains(&name.to_lowercase())
}

#[tauri::command]
pub async fn scan(app: AppHandle, state: Shared<'_>, keep: bool) -> Result<ScanView, String> {
    // `keep` false only measures: the preview that Cleanup may be showing stays valid.
    let state = state.inner().clone();
    let busy = Busy::take(&state)?;
    blocking(move || {
        let _busy = busy;
        let bases = Bases::for_this_computer().ok_or("known folders are unavailable")?;
        let elevated = system::is_elevated();
        let skip = excluded(&state.data);

        // Rules for programs that are not installed have no folders and are not shown.
        let mut wanted: Vec<(Rule, Vec<PathBuf>)> = rules::built_in()
            .into_iter()
            .map(|rule| {
                let folders = rule.folders(&bases);
                (rule, folders)
            })
            .filter(|(_, folders)| !folders.is_empty())
            .collect();

        let scannable: Vec<(&Rule, Vec<PathBuf>)> = wanted
            .iter()
            .filter(|(rule, _)| elevated || !rule.requires_admin)
            .map(|(rule, folders)| (rule, folders.clone()))
            .collect();
        let total = scannable.len();
        let done = AtomicU64::new(0);
        let mut results = cleanup::scan_all(&scannable, &running(), &state.cancel, &|_| {
            let done = done.fetch_add(1, Ordering::SeqCst) as usize + 1;
            // Progress is informative: a failed notification must not stop the scan.
            if keep {
                let _ = app.emit("scan-progress", Progress { done, total });
            }
        })
        .into_iter();
        if state.cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }

        let mut views = Vec::new();
        let mut items = Vec::new();
        for (rule, folders) in wanted.drain(..) {
            let needs_admin = rule.requires_admin && !elevated;
            let mut result = if needs_admin {
                Scan::default()
            } else {
                results.next().unwrap_or_default()
            };
            result
                .files
                .retain(|f| !skip.iter().any(|e| safety::is_within(e, &f.path)));
            views.push(RuleView {
                id: rule.id.clone(),
                category: rule.category.clone(),
                name: rule.name.clone(),
                info: rule.info.clone(),
                source: rule.source.clone(),
                risk: rule.risk,
                selected_by_default: rule.default,
                needs_admin,
                blocked_by: result.blocked_by.clone(),
                folders: folders.iter().map(|f| f.display().to_string()).collect(),
                files: result.files.len(),
                bytes: result.bytes(),
            });
            items.push((rule, result));
        }

        let drives: Vec<String> = system::fixed_drives()
            .into_iter()
            .map(|d| d.mount)
            .collect();
        let bins = recycle::query(&drives);
        let id = state.next_id.fetch_add(1, Ordering::SeqCst);
        if keep {
            *lock(&state.session)? = Some(Session {
                id,
                items,
                bins: bins.clone(),
            });
        }
        Ok(ScanView {
            id,
            rules: views,
            bins,
        })
    })
    .await
}

#[derive(Serialize)]
pub struct FileView {
    index: usize,
    path: String,
    size: u64,
}

#[tauri::command]
pub fn scan_files(
    state: Shared<'_>,
    scan_id: u64,
    rule_id: String,
    offset: usize,
    limit: usize,
) -> Result<Vec<FileView>, String> {
    let session = lock(&state.session)?;
    let session = session
        .as_ref()
        .filter(|s| s.id == scan_id)
        .ok_or("the preview has expired")?;
    let (_, scan) = session
        .items
        .iter()
        .find(|(r, _)| r.id == rule_id)
        .ok_or("unknown rule")?;
    Ok(scan
        .files
        .iter()
        .enumerate()
        .skip(offset)
        .take(limit.min(500))
        .map(|(index, f)| FileView {
            index,
            path: f.path.display().to_string(),
            size: f.size,
        })
        .collect())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    rule_id: String,
    excluded: HashSet<usize>,
}

#[tauri::command]
pub async fn clean(
    state: Shared<'_>,
    scan_id: u64,
    selection: Vec<Selection>,
    drives: Vec<String>,
    dry_run: bool,
) -> Result<Report, String> {
    let state = state.inner().clone();
    let busy = Busy::take(&state)?;
    blocking(move || {
        let _busy = busy;
        let mut slot = lock(&state.session)?;
        let session = slot
            .take()
            .filter(|s| s.id == scan_id)
            .ok_or("the preview has expired")?;
        let is_running = running();
        let mut total = Report::default();

        for chosen in &selection {
            let Some((rule, scan)) = session.items.iter().find(|(r, _)| r.id == chosen.rule_id)
            else {
                continue;
            };
            let report = cleanup::clean(
                rule,
                scan,
                &chosen.excluded,
                dry_run,
                &is_running,
                &state.cancel,
            );
            total.deleted += report.deleted;
            total.bytes += report.bytes;
            total.skipped += report.skipped;
            if !dry_run {
                record(
                    &state,
                    "clean",
                    &rule.id,
                    "",
                    report.deleted,
                    report.bytes,
                    report.skipped,
                )?;
            }
        }

        // Only drives that were part of the preview can be emptied.
        for bin in session.bins.iter().filter(|b| drives.contains(&b.drive)) {
            if state.cancel.load(Ordering::SeqCst) {
                break;
            }
            if dry_run || recycle::empty(&bin.drive) {
                total.deleted += bin.items;
                total.bytes += bin.bytes;
                if !dry_run {
                    record(&state, "bin", &bin.drive, "", bin.items, bin.bytes, 0)?;
                }
            } else {
                total.skipped += bin.items;
            }
        }

        // A simulation keeps the preview; a real cleanup makes it stale.
        if dry_run {
            *slot = Some(session);
        }
        Ok(total)
    })
    .await
}

pub(crate) fn record(
    state: &AppState,
    kind: &str,
    target: &str,
    detail: &str,
    files: u64,
    bytes: u64,
    skipped: u64,
) -> Result<(), String> {
    let operation = Operation {
        kind: kind.into(),
        target: target.into(),
        detail: detail.into(),
        files: files as i64,
        bytes: bytes as i64,
        skipped: skipped as i64,
        ..Default::default()
    };
    lock(&state.history)?
        .add(&operation)
        .map(|_| ())
        .map_err(text)
}

#[tauri::command]
pub fn cancel(state: Shared<'_>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn history(state: Shared<'_>) -> Result<Vec<Operation>, String> {
    lock(&state.history)?.latest(200).map_err(text)
}

#[tauri::command]
pub async fn revert(state: Shared<'_>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    // Off the interface thread: reverting can wait for the Windows permission prompt.
    blocking(move || revert_now(&state, id)).await
}

fn revert_now(state: &AppState, id: i64) -> Result<(), String> {
    let history = lock(&state.history)?;
    let operation = history.get(id).map_err(text)?.ok_or("unknown operation")?;
    if !operation.reversible || operation.reverted {
        return Err("this operation cannot be reverted".into());
    }
    let newer = history.latest(1000).map_err(text)?;
    if newer.iter().any(|o| {
        o.id > id && o.kind == operation.kind && o.target == operation.target && !o.reverted
    }) {
        return Err("revert the newer change to this entry first".into());
    }
    if operation.kind == "tuning" {
        let previous: Tuning =
            serde_json::from_str(operation.previous.as_deref().ok_or("no previous state")?)
                .map_err(text)?;
        processes::set_tuning(
            previous.pid,
            previous.created,
            previous.priority,
            previous.affinity,
        )
        .map_err(text)?;
        return history.mark_reverted(id).map_err(text);
    }
    let previous = operation.previous.as_deref().ok_or("no previous state")?;
    if operation.kind == "keymap" {
        return crate::desktop::revert_keymap(&history, id, previous);
    }
    if ["privacy", "service", "power"].contains(&operation.kind.as_str()) {
        return crate::tune_commands::revert_change(&history, id, previous);
    }
    crate::apps_commands::revert_startup(&history, id, previous)
}

#[tauri::command]
pub fn get_settings(state: Shared<'_>) -> Settings {
    Settings::load(&state.data.join("settings.json"))
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: Shared<'_>, settings: Settings) -> Result<(), String> {
    settings
        .save(&state.data.join("settings.json"))
        .map_err(text)?;
    // Turning notices on or off shows or removes the tray icon.
    crate::desktop::apply(&app);
    Ok(())
}

/// Runs `work` on a lazily created sampler held in `slot`.
fn with<S, T>(
    slot: &Mutex<Option<S>>,
    create: impl FnOnce() -> Result<S, String>,
    work: impl FnOnce(&mut S) -> Result<T, String>,
) -> Result<T, String> {
    let mut slot = lock(slot)?;
    if slot.is_none() {
        *slot = Some(create()?);
    }
    work(slot.as_mut().ok_or("internal state is unavailable")?)
}

#[tauri::command]
pub async fn performance(state: Shared<'_>) -> Result<Performance, String> {
    let state = state.inner().clone();
    blocking(move || with(&state.sampler, Sampler::new, |s| Ok(s.read()))).await
}

#[derive(Serialize)]
pub struct ConnectionView {
    name: String,
    #[serde(flatten)]
    connection: Connection,
}

#[tauri::command]
pub async fn connections() -> Result<Vec<ConnectionView>, String> {
    blocking(|| {
        let names = system::process_names();
        Ok(connections::list()
            .into_iter()
            .map(|connection| ConnectionView {
                name: names.get(&connection.pid).cloned().unwrap_or_default(),
                connection,
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn processes(state: Shared<'_>) -> Result<Vec<Row>, String> {
    let state = state.inner().clone();
    blocking(move || with(&state.processes, Processes::new, |p| Ok(p.list()))).await
}

fn identity(created: &str) -> Result<u64, String> {
    created
        .parse()
        .map_err(|_| "invalid process identity".to_string())
}

#[tauri::command]
pub async fn process_details(
    state: Shared<'_>,
    pid: u32,
    created: String,
) -> Result<Details, String> {
    let state = state.inner().clone();
    blocking(move || {
        let created = identity(&created)?;
        with(&state.processes, Processes::new, |p| {
            p.details(pid, created).map_err(text)
        })
    })
    .await
}

fn label(pid: u32, created: u64) -> String {
    let name = processes::executable(pid, created)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    format!("{} ({pid})", name.unwrap_or_default())
}

#[tauri::command]
pub async fn end_process(
    state: Shared<'_>,
    pid: u32,
    created: String,
    tree: bool,
) -> Result<TreeResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let created = identity(&created)?;
        let target = label(pid, created);
        let result = if tree {
            processes::terminate_tree(pid, created).map_err(text)?
        } else {
            processes::terminate(pid, created).map_err(text)?;
            TreeResult {
                ended: 1,
                refused: 0,
            }
        };
        record(
            &state,
            "process",
            &target,
            "",
            u64::from(result.ended),
            0,
            u64::from(result.refused),
        )?;
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn tune_process(
    state: Shared<'_>,
    pid: u32,
    created: String,
    priority: Option<Priority>,
    affinity: Option<String>,
) -> Result<(), String> {
    let state = state.inner().clone();
    blocking(move || {
        let created = identity(&created)?;
        let affinity = affinity.as_deref().map(identity).transpose()?;
        let target = label(pid, created);
        let history = lock(&state.history)?;
        let previous = processes::set_tuning(pid, created, priority, affinity).map_err(text)?;
        let operation = Operation {
            kind: "tuning".into(),
            target,
            reversible: true,
            previous: Some(serde_json::to_string(&previous).map_err(text)?),
            ..Default::default()
        };
        history.add(&operation).map(|_| ()).map_err(text)
    })
    .await
}

#[tauri::command]
pub async fn open_process_location(pid: u32, created: String) -> Result<(), String> {
    blocking(move || {
        let path = processes::executable(pid, identity(&created)?).map_err(text)?;
        reveal(&path)
    })
    .await
}

pub(crate) fn windows_folder() -> Result<PathBuf, String> {
    Ok(nitido_core::folders::windows())
}

/// Shows `path` selected in the File Explorer.
pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    // The path comes from the backend, not from the page; file names cannot contain quotes.
    std::process::Command::new(windows_folder()?.join("explorer.exe"))
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(|_| ())
        .map_err(text)
}
