//! What takes up space: an in-memory tree of one folder or drive, built without following links.
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::safety;

const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x0004_0000;
const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const CLOUD_ONLY: u32 = OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS;
/// 100 ns ticks between 1601 and 1970.
const EPOCH: u64 = 116_444_736_000_000_000;
const DAY: u64 = 86_400 * 10_000_000;

/// Folder names whose contents belong to a program or a tool and are never offered for removal.
const MANAGED: [&str; 8] = [
    "$recycle.bin",
    "system volume information",
    "steamapps",
    "windowsapps",
    "xboxgames",
    "epic games",
    "node_modules",
    ".git",
];

#[derive(Debug, Clone)]
pub struct File {
    pub name: OsString,
    pub folder: u32,
    pub size: u64,
    pub modified: u64,
    pub attributes: u32,
}

impl File {
    /// Kept only in the cloud: it takes no space here and reading it would download it.
    pub fn online_only(&self) -> bool {
        self.attributes & CLOUD_ONLY != 0
    }
}

#[derive(Debug, Clone)]
pub struct Folder {
    pub name: OsString,
    pub parent: Option<u32>,
    pub size: u64,
    pub files: u64,
    pub folders: Vec<u32>,
    pub own: std::ops::Range<u32>,
    pub attributes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Video,
    Image,
    Audio,
    Document,
    Archive,
    Program,
    Code,
    Other,
}

pub fn category(name: &str) -> Category {
    let extension = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    match extension.as_deref().unwrap_or("") {
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" | "flv" | "mpg" | "mpeg" => {
            Category::Video
        }
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "tif" | "tiff" | "raw"
        | "cr2" | "nef" | "arw" | "psd" | "svg" => Category::Image,
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "opus" => Category::Audio,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
        | "txt" | "rtf" | "epub" | "md" | "csv" => Category::Document,
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" | "iso" | "img" | "vhd"
        | "vhdx" | "cab" => Category::Archive,
        "exe" | "dll" | "msi" | "msix" | "appx" | "sys" | "pak" | "bin" => Category::Program,
        "rs" | "js" | "ts" | "tsx" | "py" | "cs" | "cpp" | "c" | "h" | "java" | "go" | "php"
        | "html" | "css" | "json" | "toml" | "yaml" | "xml" => Category::Code,
        _ => Category::Other,
    }
}

#[derive(Debug, Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

pub struct Analysis {
    pub root: PathBuf,
    pub folders: Vec<Folder>,
    pub files: Vec<File>,
    /// Folders that could not be read, so their size is missing from the totals.
    pub unreadable: u64,
    /// Trees whose contents are never offered for removal.
    pub protected: Vec<PathBuf>,
}

/// Windows, program and application data folders of this computer.
pub fn system_trees() -> Vec<PathBuf> {
    [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
    ]
    .iter()
    .filter_map(|name| std::env::var_os(name).map(PathBuf::from))
    .chain(dirs::data_local_dir())
    .chain(dirs::data_dir())
    .chain(dirs::home_dir().map(|home| home.join("AppData")))
    .collect()
}

struct Node {
    name: OsString,
    attributes: u32,
    files: Vec<File>,
    folders: Vec<Node>,
}

struct Walk<'a> {
    excluded: &'a [PathBuf],
    cancel: &'a AtomicBool,
    progress: &'a Progress,
    unreadable: AtomicU64,
}

impl Walk<'_> {
    fn folder(&self, path: &Path, name: OsString, attributes: u32) -> Node {
        let mut node = Node {
            name,
            attributes,
            files: Vec::new(),
            folders: Vec::new(),
        };
        if self.cancel.load(Ordering::Relaxed) {
            return node;
        }
        let Ok(entries) = std::fs::read_dir(path) else {
            self.unreadable.fetch_add(1, Ordering::Relaxed);
            return node;
        };
        let mut inner = Vec::new();
        let mut bytes = 0;
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            // Symbolic links and junctions lead elsewhere; cloud folders are not links.
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let path = entry.path();
                if !self.excluded.iter().any(|e| same(e, &path)) {
                    inner.push((path, entry.file_name(), meta.file_attributes()));
                }
            } else {
                let file = File {
                    name: entry.file_name(),
                    folder: 0,
                    size: meta.file_size(),
                    modified: meta.last_write_time().max(meta.creation_time()),
                    attributes: meta.file_attributes(),
                };
                if !file.online_only() {
                    bytes += file.size;
                }
                node.files.push(file);
            }
        }
        self.progress
            .files
            .fetch_add(node.files.len() as u64, Ordering::Relaxed);
        self.progress.bytes.fetch_add(bytes, Ordering::Relaxed);
        node.folders = inner
            .into_par_iter()
            .map(|(path, name, attributes)| self.folder(&path, name, attributes))
            .collect();
        node
    }
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Walks `root`. Returns `None` if it was cancelled or the root cannot be listed.
pub fn analyze(
    root: &Path,
    excluded: &[PathBuf],
    cancel: &AtomicBool,
    progress: &Progress,
) -> Option<Analysis> {
    std::fs::read_dir(root).ok()?;
    let walk = Walk {
        excluded,
        cancel,
        progress,
        unreadable: AtomicU64::new(0),
    };
    // Half the processors, so the computer stays usable while it runs.
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(2, 6));
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(8 << 20)
        .build()
        .ok()?;
    let tree = pool.install(|| walk.folder(root, root.as_os_str().to_owned(), 0));
    if cancel.load(Ordering::Relaxed) {
        return None;
    }

    let mut folders: Vec<Folder> = Vec::new();
    let mut files: Vec<File> = Vec::new();
    let mut pending = vec![(tree, None::<u32>)];
    while let Some((node, parent)) = pending.pop() {
        let id = folders.len() as u32;
        let start = files.len() as u32;
        let mut size = 0;
        let count = node.files.len() as u64;
        for mut file in node.files {
            file.folder = id;
            if !file.online_only() {
                size += file.size;
            }
            files.push(file);
        }
        folders.push(Folder {
            name: node.name,
            parent,
            size,
            files: count,
            folders: Vec::new(),
            own: start..files.len() as u32,
            attributes: node.attributes,
        });
        if let Some(parent) = parent {
            folders[parent as usize].folders.push(id);
        }
        pending.extend(node.folders.into_iter().map(|child| (child, Some(id))));
    }
    // Parents always come before their children, so one backward pass adds everything up.
    for index in (1..folders.len()).rev() {
        let (size, count) = (folders[index].size, folders[index].files);
        if let Some(parent) = folders[index].parent {
            folders[parent as usize].size += size;
            folders[parent as usize].files += count;
        }
    }
    for index in 0..folders.len() {
        let mut children = std::mem::take(&mut folders[index].folders);
        children.sort_by_key(|&c| std::cmp::Reverse(folders[c as usize].size));
        folders[index].folders = children;
    }
    Some(Analysis {
        root: root.to_path_buf(),
        folders,
        files,
        unreadable: walk.unreadable.into_inner(),
        protected: system_trees(),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub size: u64,
    /// Seconds since 1970; zero for folders.
    pub modified: u64,
    /// Files inside, for folders.
    pub files: u64,
    pub online: bool,
    /// Whether it may be sent to the Recycle Bin from here.
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Slice {
    pub key: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependencies {
    #[serde(flatten)]
    pub folder: Entry,
    pub kind: &'static str,
    /// Days since a file next to it changed; unknown if the project folder holds no files.
    pub idle_days: Option<u64>,
}

fn now() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    EPOCH + (since.as_nanos() / 100) as u64
}

fn seconds(filetime: u64) -> u64 {
    filetime.saturating_sub(EPOCH) / 10_000_000
}

impl Analysis {
    pub fn folder_path(&self, id: u32) -> Option<PathBuf> {
        let mut names = Vec::new();
        let mut next = self.folders.get(id as usize)?;
        while let Some(parent) = next.parent {
            names.push(&next.name);
            next = &self.folders[parent as usize];
        }
        let mut path = self.root.clone();
        path.extend(names.into_iter().rev());
        Some(path)
    }

    pub fn file_path(&self, id: u32) -> Option<PathBuf> {
        let file = self.files.get(id as usize)?;
        Some(self.folder_path(file.folder)?.join(&file.name))
    }

    /// Whether something at `path` may be sent to the Recycle Bin.
    pub fn may_remove(&self, path: &Path) -> bool {
        if !safety::is_within(&self.root, path) {
            return false;
        }
        let managed = path.components().any(|part| match part {
            Component::Normal(name) => {
                let name = name.to_string_lossy().to_lowercase();
                MANAGED.contains(&name.as_str())
            }
            _ => false,
        });
        !managed
            && !self
                .protected
                .iter()
                .any(|tree| same(tree, path) || safety::is_within(tree, path))
    }

    pub fn file_entry(&self, id: u32) -> Option<Entry> {
        let file = self.files.get(id as usize)?;
        let path = self.file_path(id)?;
        let name = file.name.to_string_lossy().into_owned();
        let library = name.to_lowercase();
        let removable = self.may_remove(&path)
            && file.attributes & SYSTEM == 0
            && !library.ends_with(".dll")
            && !library.ends_with(".sys");
        Some(Entry {
            id,
            name,
            path: path.display().to_string(),
            size: file.size,
            modified: seconds(file.modified),
            files: 0,
            online: file.online_only(),
            removable,
        })
    }

    pub fn folder_entry(&self, id: u32) -> Option<Entry> {
        let folder = self.folders.get(id as usize)?;
        let path = self.folder_path(id)?;
        Some(Entry {
            id,
            name: folder.name.to_string_lossy().into_owned(),
            removable: folder.parent.is_some()
                && folder.attributes & (SYSTEM | HIDDEN) == 0
                && self.may_remove(&path),
            path: path.display().to_string(),
            size: folder.size,
            modified: 0,
            files: folder.files,
            online: false,
        })
    }

    fn biggest(&self, mut ids: Vec<u32>, limit: usize) -> Vec<Entry> {
        ids.sort_by_key(|&i| std::cmp::Reverse(self.files[i as usize].size));
        ids.into_iter()
            .take(limit)
            .filter_map(|i| self.file_entry(i))
            .collect()
    }

    fn files_where(&self, keep: impl Fn(&File) -> bool) -> Vec<u32> {
        (0..self.files.len() as u32)
            .filter(|&i| keep(&self.files[i as usize]))
            .collect()
    }

    /// Subfolders (biggest first) and the biggest files directly inside a folder.
    pub fn contents(&self, id: u32, limit: usize) -> Option<(Vec<Entry>, Vec<Entry>)> {
        let folder = self.folders.get(id as usize)?;
        let folders = folder
            .folders
            .iter()
            .take(limit)
            .filter_map(|&i| self.folder_entry(i))
            .collect();
        Some((folders, self.biggest(folder.own.clone().collect(), limit)))
    }

    /// The folders leading to `id`, starting at the root.
    pub fn trail(&self, id: u32) -> Vec<(u32, String)> {
        let mut result = Vec::new();
        let mut next = self.folders.get(id as usize).map(|_| id);
        while let Some(id) = next {
            let folder = &self.folders[id as usize];
            result.push((id, folder.name.to_string_lossy().into_owned()));
            next = folder.parent;
        }
        result.reverse();
        result
    }

    pub fn largest(&self, kind: Option<Category>, limit: usize) -> Vec<Entry> {
        let ids = self.files_where(|f| {
            !f.online_only() && kind.is_none_or(|k| category(&f.name.to_string_lossy()) == k)
        });
        self.biggest(ids, limit)
    }

    /// Big files of the user's that have not changed for `days`.
    pub fn old(&self, days: u64, min_size: u64, limit: usize) -> Vec<Entry> {
        let before = now().saturating_sub(days * DAY);
        let ids =
            self.files_where(|f| !f.online_only() && f.size >= min_size && f.modified <= before);
        self.biggest(ids, usize::MAX)
            .into_iter()
            .filter(|e| e.removable)
            .take(limit)
            .collect()
    }

    pub fn empty_files(&self, limit: usize) -> Vec<Entry> {
        self.files_where(|f| f.size == 0 && f.attributes & (SYSTEM | HIDDEN | CLOUD_ONLY) == 0)
            .into_iter()
            .filter_map(|i| self.file_entry(i))
            .filter(|e| e.removable)
            .take(limit)
            .collect()
    }

    /// Folders with nothing at all inside. Unreadable ones look the same, so removal checks again.
    pub fn empty_folders(&self, limit: usize) -> Vec<Entry> {
        (0..self.folders.len() as u32)
            .filter(|&i| {
                let folder = &self.folders[i as usize];
                folder.folders.is_empty() && folder.own.is_empty()
            })
            .filter_map(|i| self.folder_entry(i))
            .filter(|e| e.removable)
            .filter(|e| std::fs::read_dir(&e.path).is_ok_and(|mut d| d.next().is_none()))
            .take(limit)
            .collect()
    }

    pub fn by_category(&self) -> Vec<Slice> {
        let mut totals: HashMap<Category, (u64, u64)> = HashMap::new();
        for file in self.files.iter().filter(|f| !f.online_only()) {
            let total = totals
                .entry(category(&file.name.to_string_lossy()))
                .or_default();
            total.0 += file.size;
            total.1 += 1;
        }
        sorted(totals.into_iter().map(|(key, (bytes, files))| Slice {
            key: format!("{key:?}").to_lowercase(),
            bytes,
            files,
        }))
    }

    pub fn by_extension(&self, limit: usize) -> Vec<Slice> {
        let mut totals: HashMap<String, (u64, u64)> = HashMap::new();
        for file in self.files.iter().filter(|f| !f.online_only()) {
            let name = file.name.to_string_lossy();
            let extension = match name.rsplit_once('.') {
                Some((stem, e)) if !stem.is_empty() && e.len() <= 10 => e.to_lowercase(),
                _ => String::new(),
            };
            let total = totals.entry(extension).or_default();
            total.0 += file.size;
            total.1 += 1;
        }
        let mut result =
            sorted(
                totals
                    .into_iter()
                    .map(|(key, (bytes, files))| Slice { key, bytes, files }),
            );
        result.truncate(limit);
        result
    }

    /// The folder at `path`, if it is inside the analyzed tree.
    pub fn find(&self, path: &Path) -> Option<u32> {
        if same(path, &self.root) {
            return Some(0);
        }
        let parent = self.find(path.parent()?)?;
        let name = path.file_name()?;
        self.folders[parent as usize]
            .folders
            .iter()
            .copied()
            .find(|&i| self.folders[i as usize].name.eq_ignore_ascii_case(name))
    }

    /// Biggest folders where applications and games install themselves or keep their data.
    pub fn applications(&self, containers: &[PathBuf], limit: usize) -> Vec<Entry> {
        let mut ids: Vec<u32> = containers
            .iter()
            .filter_map(|c| self.find(c))
            .flat_map(|i| self.folders[i as usize].folders.iter().copied())
            .collect();
        // Game libraries can be on any drive.
        for folder in &self.folders {
            if folder.name.eq_ignore_ascii_case("steamapps") {
                for &child in &folder.folders {
                    if self.folders[child as usize]
                        .name
                        .eq_ignore_ascii_case("common")
                    {
                        ids.extend(&self.folders[child as usize].folders);
                    }
                }
            }
        }
        ids.sort_by_key(|&i| std::cmp::Reverse(self.folders[i as usize].size));
        ids.dedup();
        ids.into_iter()
            .take(limit)
            .filter_map(|i| self.folder_entry(i))
            .collect()
    }

    fn dependency_kind(&self, id: u32) -> Option<&'static str> {
        let folder = &self.folders[id as usize];
        let parent = &self.folders[folder.parent? as usize];
        let beside = |wanted: &str| {
            self.files[parent.own.start as usize..parent.own.end as usize]
                .iter()
                .any(|f| f.name.eq_ignore_ascii_case(wanted))
        };
        let inside = |wanted: &str| {
            self.files[folder.own.start as usize..folder.own.end as usize]
                .iter()
                .any(|f| f.name.eq_ignore_ascii_case(wanted))
        };
        match folder.name.to_str()? {
            "node_modules" if beside("package.json") => Some("node"),
            "target" if beside("Cargo.toml") => Some("cargo"),
            ".venv" | "venv" if inside("pyvenv.cfg") => Some("python"),
            "vendor" if beside("composer.json") => Some("composer"),
            _ => None,
        }
    }

    /// Big dependency and build folders of projects. They are reported, never removed from here.
    pub fn dependencies(&self, min_size: u64, limit: usize) -> Vec<Dependencies> {
        let mut result = Vec::new();
        let mut pending = vec![0u32];
        while let Some(id) = pending.pop() {
            if let Some(kind) = self.dependency_kind(id) {
                let folder = &self.folders[id as usize];
                if folder.size < min_size {
                    continue;
                }
                let parent = &self.folders[folder.parent.unwrap_or(0) as usize];
                let newest = self.files[parent.own.start as usize..parent.own.end as usize]
                    .iter()
                    .map(|f| f.modified)
                    .max();
                let path = self.folder_path(id).unwrap_or_default();
                // Installed applications carry their own node_modules; those are not projects.
                let hidden_tool = self
                    .trail(id)
                    .iter()
                    .rev()
                    .skip(1)
                    .any(|(folder, name)| *folder != 0 && name.starts_with('.'));
                if hidden_tool || self.protected.iter().any(|t| safety::is_within(t, &path)) {
                    continue;
                }
                if let Some(entry) = self.folder_entry(id) {
                    result.push(Dependencies {
                        folder: entry,
                        kind,
                        idle_days: newest.map(|time| now().saturating_sub(time) / DAY),
                    });
                }
                // Nested ones are part of this one.
                continue;
            }
            pending.extend(&self.folders[id as usize].folders);
        }
        result.sort_by_key(|d| std::cmp::Reverse(d.folder.size));
        result.truncate(limit);
        result
    }

    /// Files of 1 MB or more, biggest first, as CSV.
    pub fn to_csv(&self, limit: usize) -> String {
        let mut ids = self.files_where(|f| f.size >= 1 << 20);
        ids.sort_by_key(|&i| std::cmp::Reverse(self.files[i as usize].size));
        let mut text = String::from("path,bytes,modified\r\n");
        for id in ids.into_iter().take(limit) {
            if let Some(path) = self.file_path(id) {
                let file = &self.files[id as usize];
                text.push_str(&format!(
                    "{},{},{}\r\n",
                    csv_field(&path.display().to_string()),
                    file.size,
                    date(seconds(file.modified)),
                ));
            }
        }
        text
    }
}

fn sorted(slices: impl Iterator<Item = Slice>) -> Vec<Slice> {
    let mut result: Vec<Slice> = slices.collect();
    result.sort_by_key(|s| std::cmp::Reverse(s.bytes));
    result
}

/// Quoted, and never readable as a spreadsheet formula.
pub fn csv_field(text: &str) -> String {
    let guard = if text.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

/// `YYYY-MM-DD` (UTC) from seconds since 1970.
pub fn date(seconds: u64) -> String {
    // Days-to-civil conversion by Howard Hinnant.
    let z = (seconds / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
