//! Commands of the storage analyzer. The window picks roots, folders and files by number only.
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use nitido_core::duplicates::{self, Group, GroupView, Removed};
use nitido_core::storage::{self, Analysis, Category, Dependencies, Entry, Progress, Slice};
use nitido_core::system;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::commands::{blocking, lock, record, reveal, text, windows_folder, Busy, Shared};

const ROWS: usize = 200;

pub struct Stored {
    id: u64,
    analysis: Analysis,
    groups: Vec<Group>,
}

#[derive(Serialize)]
pub struct Root {
    label: String,
    path: PathBuf,
}

fn places() -> Vec<Root> {
    let drives = system::fixed_drives().into_iter().map(|d| Root {
        label: d.mount.clone(),
        path: d.mount.into(),
    });
    let folders = [
        ("profile", dirs::home_dir()),
        ("downloads", dirs::download_dir()),
        ("documents", dirs::document_dir()),
        ("desktop", dirs::desktop_dir()),
        ("pictures", dirs::picture_dir()),
        ("videos", dirs::video_dir()),
        ("music", dirs::audio_dir()),
    ]
    .into_iter()
    .filter_map(|(label, path)| {
        Some(Root {
            label: label.into(),
            path: path?,
        })
    });
    drives.chain(folders).collect()
}

#[tauri::command]
pub async fn storage_roots() -> Result<Vec<Root>, String> {
    blocking(|| Ok(places())).await
}

fn exclusions_file(data: &Path) -> PathBuf {
    data.join("exclusions.json")
}

pub(crate) fn excluded(data: &Path) -> Vec<PathBuf> {
    std::fs::read(exclusions_file(data))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_excluded(data: &Path, folders: &[PathBuf]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(folders).map_err(text)?;
    std::fs::write(exclusions_file(data), json).map_err(text)
}

#[derive(Serialize)]
pub struct Summary {
    id: u64,
    size: u64,
    files: u64,
    unreadable: u64,
    categories: Vec<Slice>,
    extensions: Vec<Slice>,
    applications: Vec<Entry>,
    dependencies: Vec<Dependencies>,
}

#[derive(Serialize, Clone)]
struct Walked {
    files: u64,
    bytes: u64,
}

fn application_folders() -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramData"]
        .iter()
        .filter_map(|name| std::env::var_os(name).map(PathBuf::from))
        .chain(dirs::data_local_dir())
        .chain(dirs::data_dir())
        .collect()
}

#[tauri::command]
pub async fn analyze_storage(
    app: AppHandle,
    state: Shared<'_>,
    root: usize,
) -> Result<Summary, String> {
    let state = state.inner().clone();
    let busy = Busy::take(&state)?;
    blocking(move || {
        let _busy = busy;
        let root = places().into_iter().nth(root).ok_or("unknown location")?;
        // The previous tree can be large: free it before building the next one.
        *lock(&state.analysis)? = None;
        let skip = excluded(&state.data);
        let progress = Progress::default();
        let finished = AtomicU64::new(0);
        let analysis = std::thread::scope(|scope| {
            scope.spawn(|| {
                while finished.load(Ordering::SeqCst) == 0 {
                    std::thread::sleep(Duration::from_millis(300));
                    let walked = Walked {
                        files: progress.files.load(Ordering::Relaxed),
                        bytes: progress.bytes.load(Ordering::Relaxed),
                    };
                    let _ = app.emit("storage-progress", walked);
                }
            });
            let analysis = storage::analyze(&root.path, &skip, &state.cancel, &progress);
            finished.store(1, Ordering::SeqCst);
            analysis
        });
        let analysis = analysis.ok_or_else(|| {
            if state.cancel.load(Ordering::SeqCst) {
                "cancelled".to_string()
            } else {
                "this location cannot be read".to_string()
            }
        })?;
        let id = state.next_id.fetch_add(1, Ordering::SeqCst);
        let summary = Summary {
            id,
            size: analysis.folders[0].size,
            files: analysis.folders[0].files,
            unreadable: analysis.unreadable,
            categories: analysis.by_category(),
            extensions: analysis.by_extension(15),
            applications: analysis.applications(&application_folders(), 30),
            dependencies: analysis.dependencies(50 << 20, 50),
        };
        *lock(&state.analysis)? = Some(Stored {
            id,
            analysis,
            groups: Vec::new(),
        });
        Ok(summary)
    })
    .await
}

/// Runs `work` on the analysis the window is looking at.
fn current<T>(
    state: &Shared<'_>,
    id: u64,
    work: impl FnOnce(&mut Stored) -> Result<T, String>,
) -> Result<T, String> {
    let mut slot = lock(&state.analysis)?;
    let stored = slot
        .as_mut()
        .filter(|s| s.id == id)
        .ok_or("the analysis has expired")?;
    work(stored)
}

#[derive(Serialize)]
pub struct Contents {
    trail: Vec<(u32, String)>,
    folders: Vec<Entry>,
    files: Vec<Entry>,
}

#[tauri::command]
pub fn storage_folder(state: Shared<'_>, id: u64, folder: u32) -> Result<Contents, String> {
    current(&state, id, |s| {
        let (folders, files) = s.analysis.contents(folder, ROWS).ok_or("unknown folder")?;
        Ok(Contents {
            trail: s.analysis.trail(folder),
            folders,
            files,
        })
    })
}

#[tauri::command]
pub async fn storage_list(
    state: Shared<'_>,
    id: u64,
    list: String,
    category: Option<Category>,
) -> Result<Vec<Entry>, String> {
    current(&state, id, |s| {
        Ok(match list.as_str() {
            "large" => s.analysis.largest(category, ROWS),
            "old" => s.analysis.old(365, 10 << 20, ROWS),
            "emptyFiles" => s.analysis.empty_files(ROWS),
            "emptyFolders" => s.analysis.empty_folders(ROWS),
            _ => return Err("unknown list".into()),
        })
    })
}

#[tauri::command]
pub async fn find_duplicates(state: Shared<'_>, id: u64) -> Result<Vec<GroupView>, String> {
    let state = state.inner().clone();
    let busy = Busy::take(&state)?;
    blocking(move || {
        let _busy = busy;
        let mut slot = lock(&state.analysis)?;
        let stored = slot
            .as_mut()
            .filter(|s| s.id == id)
            .ok_or("the analysis has expired")?;
        let checked = AtomicU64::new(0);
        let mut groups = duplicates::find(&stored.analysis, 1 << 20, &state.cancel, &checked);
        if state.cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        groups.truncate(ROWS);
        let views = groups
            .iter()
            .map(|g| GroupView {
                size: g.size,
                files: g
                    .files
                    .iter()
                    .filter_map(|&i| stored.analysis.file_entry(i))
                    .collect(),
            })
            .collect();
        stored.groups = groups;
        Ok(views)
    })
    .await
}

#[tauri::command]
pub async fn recycle_items(
    state: Shared<'_>,
    id: u64,
    files: HashSet<u32>,
    folders: HashSet<u32>,
) -> Result<Removed, String> {
    let state = state.inner().clone();
    let busy = Busy::take(&state)?;
    blocking(move || {
        let _busy = busy;
        let slot = lock(&state.analysis)?;
        let stored = slot
            .as_ref()
            .filter(|s| s.id == id)
            .ok_or("the analysis has expired")?;
        let send = duplicates::to_recycle_bin;
        let mut total = duplicates::remove_files(&stored.analysis, &stored.groups, &files, &send);
        let empty = duplicates::remove_empty_folders(&stored.analysis, &folders, &send);
        total.files += empty.files;
        total.skipped += empty.skipped;
        record(
            &state,
            "recycle",
            &stored.analysis.root.display().to_string(),
            "",
            total.files,
            total.bytes,
            total.skipped,
        )?;
        Ok(total)
    })
    .await
}

fn path_of(analysis: &Analysis, folder: bool, item: u32) -> Result<PathBuf, String> {
    if folder {
        analysis.folder_path(item)
    } else {
        analysis.file_path(item)
    }
    .ok_or_else(|| "unknown item".into())
}

#[tauri::command]
pub fn reveal_item(state: Shared<'_>, id: u64, folder: bool, item: u32) -> Result<(), String> {
    current(&state, id, |s| reveal(&path_of(&s.analysis, folder, item)?))
}

/// Leaves a folder out of later analyses and cleanups.
#[tauri::command]
pub fn exclude_folder(state: Shared<'_>, id: u64, folder: u32) -> Result<(), String> {
    let path = current(&state, id, |s| {
        if folder == 0 {
            return Err("the analyzed location cannot be excluded".into());
        }
        path_of(&s.analysis, true, folder)
    })?;
    let mut folders = excluded(&state.data);
    if !folders.contains(&path) {
        folders.push(path);
    }
    save_excluded(&state.data, &folders)
}

#[tauri::command]
pub fn exclusions(state: Shared<'_>) -> Vec<PathBuf> {
    excluded(&state.data)
}

#[tauri::command]
pub fn remove_exclusion(state: Shared<'_>, path: PathBuf) -> Result<(), String> {
    let mut folders = excluded(&state.data);
    folders.retain(|f| f != &path);
    save_excluded(&state.data, &folders)
}

/// Writes the list to the Downloads folder and shows it.
#[tauri::command]
pub async fn export_storage(state: Shared<'_>, id: u64) -> Result<String, String> {
    let csv = current(&state, id, |s| Ok(s.analysis.to_csv(100_000)))?;
    blocking(move || save_to_downloads("nitido-storage", &csv)).await
}

/// Writes a CSV file to the Downloads folder, never over an existing one, and shows it.
pub(crate) fn save_to_downloads(prefix: &str, csv: &str) -> Result<String, String> {
    let folder = dirs::download_dir().ok_or("no Downloads folder")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(text)?
        .as_secs();
    let path = folder.join(format!("{prefix}-{stamp}.csv"));
    let mut file = std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(text)?;
    // The byte order mark makes spreadsheets read the accents correctly.
    std::io::Write::write_all(&mut file, format!("\u{feff}{csv}").as_bytes()).map_err(text)?;
    reveal(&path)?;
    Ok(path.display().to_string())
}

/// Opens Windows' own tools for what needs administrator rights.
#[tauri::command]
pub fn open_windows_tool(tool: String) -> Result<(), String> {
    let windows = windows_folder()?;
    let mut command = match tool.as_str() {
        "storage" => {
            let mut command = std::process::Command::new(windows.join("explorer.exe"));
            command.arg("ms-settings:storagesense");
            command
        }
        "cleanmgr" => std::process::Command::new(windows.join("System32").join("cleanmgr.exe")),
        "restore" => std::process::Command::new(windows.join("System32").join("rstrui.exe")),
        "protection" => std::process::Command::new(
            windows
                .join("System32")
                .join("SystemPropertiesProtection.exe"),
        ),
        "update" | "troubleshoot" | "defaultApps" | "desktops" | "effects" | "notifications" => {
            let mut command = std::process::Command::new(windows.join("explorer.exe"));
            command.arg(match tool.as_str() {
                "update" => "ms-settings:windowsupdate",
                "defaultApps" => "ms-settings:defaultapps",
                "desktops" => "ms-settings:multitasking",
                "effects" => "ms-settings:easeofaccess-visualeffects",
                "notifications" => "ms-settings:notifications",
                _ => "ms-settings:troubleshoot",
            });
            command
        }
        _ => return Err("unknown tool".into()),
    };
    command.spawn().map(|_| ()).map_err(text)
}
