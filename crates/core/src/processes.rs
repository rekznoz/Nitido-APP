//! Process list and guarded actions. A process is identified by id *and* creation time,
//! so an id that Windows has reused is never acted upon.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::Threading::{
    GetPriorityClass, GetProcessAffinityMask, GetProcessTimes, IsProcessCritical, OpenProcess,
    QueryFullProcessImageNameW, SetPriorityClass, SetProcessAffinityMask, TerminateProcess,
    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
    IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_TERMINATE,
};

use crate::connections;
use crate::fileinfo::{self, Signature, Version};
use crate::gpu::GpuCounters;
use crate::pdh::Query;

/// Ending any of these can crash Windows, end the session or disable protection.
const SYSTEM_NAMES: [&str; 17] = [
    "system",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
];

/// Sustained use: this many consecutive samples at or above this share of the processor.
const HOT_SAMPLES: u8 = 5;
const WEBVIEW: &str = "msedgewebview2.exe";
const HOT_CPU: f32 = 50.0;

/// A program that borrows a system name from another folder is not protected.
pub fn is_protected_name(name: &str, path: Option<&Path>) -> bool {
    if !SYSTEM_NAMES.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return false;
    }
    let Some(path) = path else { return true };
    let path = path.to_string_lossy().to_lowercase();
    let env = |key: &str| std::env::var(key).unwrap_or_default().to_lowercase();
    [
        crate::folders::windows().to_string_lossy().to_lowercase(),
        env("ProgramFiles") + r"\windows defender",
        env("ProgramData") + r"\microsoft\windows defender",
    ]
    .iter()
    .any(|folder| path.starts_with(&format!(r"{folder}\")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Critical,
    System,
    User,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub pid: u32,
    pub parent: Option<u32>,
    /// Creation time, as text because it does not fit a JavaScript number. "0" if unreadable.
    pub created: String,
    pub name: String,
    pub path: Option<String>,
    pub company: Option<String>,
    pub cpu: f32,
    pub memory: u64,
    /// All input/output (disk, network and devices) in bytes per second, as Windows counts it.
    pub read: u64,
    pub write: u64,
    pub gpu: Option<f64>,
    pub gpu_memory: u64,
    pub connections: u32,
    pub kind: Kind,
    /// Cannot be ended or retuned from Nitido.
    pub protected: bool,
    /// High processor or memory use; says nothing about whether the program is harmful.
    pub heavy: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub path: Option<String>,
    pub command: String,
    pub company: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    pub signature: Signature,
    pub priority: Option<Priority>,
    /// Bit mask of allowed logical processors, as text.
    pub affinity: Option<String>,
    pub processors: u32,
}

/// Real-time priority is deliberately not offered: it can freeze the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

const PRIORITIES: [(Priority, u32); 5] = [
    (Priority::Idle, IDLE_PRIORITY_CLASS),
    (Priority::BelowNormal, BELOW_NORMAL_PRIORITY_CLASS),
    (Priority::Normal, NORMAL_PRIORITY_CLASS),
    (Priority::AboveNormal, ABOVE_NORMAL_PRIORITY_CLASS),
    (Priority::High, HIGH_PRIORITY_CLASS),
];

/// Settings before a change, enough to undo it while the process lives.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tuning {
    pub pid: u32,
    pub created: u64,
    pub priority: Option<Priority>,
    pub affinity: Option<u64>,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: returned by OpenProcess and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn open(pid: u32, access: u32) -> Option<Handle> {
    // SAFETY: no pointers involved.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    (!handle.is_null()).then(|| Handle(handle))
}

fn created(handle: &Handle) -> u64 {
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut creation, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: valid handle and four output pointers.
    if unsafe { GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user) } == 0 {
        return 0;
    }
    (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime)
}

fn critical(handle: &Handle) -> bool {
    let mut flag = 0;
    // SAFETY: valid handle and output pointer.
    unsafe { IsProcessCritical(handle.0, &mut flag) != 0 && flag != 0 }
}

fn image_path(handle: &Handle) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    // SAFETY: the length matches the buffer.
    if unsafe { QueryFullProcessImageNameW(handle.0, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buffer[..length as usize],
    )))
}

/// The WebView2 processes that draw Nitido's own window: descendants of this process.
fn own_webviews(system: &System) -> HashSet<u32> {
    let mut own = HashSet::from([std::process::id()]);
    let mut webviews = HashSet::new();
    loop {
        let before = own.len();
        for process in system.processes().values() {
            let pid = process.pid().as_u32();
            if process.parent().is_some_and(|p| own.contains(&p.as_u32()))
                && process.name().eq_ignore_ascii_case(WEBVIEW)
            {
                own.insert(pid);
                webviews.insert(pid);
            }
        }
        if own.len() == before {
            return webviews;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The id now belongs to another process, or it has already ended.
    Gone,
    Protected,
    Denied,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Gone => "the process is no longer running",
            Self::Protected => "the process is protected",
            Self::Denied => "Windows denied access (it may need administrator rights)",
        })
    }
}

/// Opens a process for a change after checking identity and protection on that same handle.
fn open_for(pid: u32, expected: u64, access: u32) -> Result<Handle, Refusal> {
    if pid <= 4 || pid == std::process::id() {
        return Err(Refusal::Protected);
    }
    let handle = open(pid, access | PROCESS_QUERY_LIMITED_INFORMATION).ok_or(Refusal::Denied)?;
    if expected == 0 || created(&handle) != expected {
        return Err(Refusal::Gone);
    }
    let path = image_path(&handle);
    let name = path
        .as_deref()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    let Some(name) = name else {
        return Err(Refusal::Protected);
    };
    if critical(&handle) || is_protected_name(&name, path.as_deref()) {
        return Err(Refusal::Protected);
    }
    if name.eq_ignore_ascii_case(WEBVIEW) {
        let mut system = System::new().map_err(|_| Refusal::Denied)?;
        system.refresh_processes(ProcessesToUpdate::All, true);
        if own_webviews(&system).contains(&pid) {
            return Err(Refusal::Protected);
        }
    }
    Ok(handle)
}

pub fn terminate(pid: u32, expected: u64) -> Result<(), Refusal> {
    let handle = open_for(pid, expected, PROCESS_TERMINATE)?;
    // SAFETY: a handle with terminate access.
    if unsafe { TerminateProcess(handle.0, 1) } == 0 {
        return Err(Refusal::Denied);
    }
    Ok(())
}

#[derive(Debug, Default, Serialize)]
pub struct TreeResult {
    pub ended: u32,
    pub refused: u32,
}

/// `(pid, parent, created)` of every descendant of `root`, deepest first.
pub fn descendants(processes: &[(u32, Option<u32>, u64)], root: u32) -> Vec<(u32, u64)> {
    let Some(&(_, _, root_created)) = processes.iter().find(|p| p.0 == root) else {
        return Vec::new();
    };
    let mut found = vec![(root, root_created)];
    let mut index = 0;
    while index < found.len() {
        let (parent, parent_created) = found[index];
        for &(pid, their_parent, created) in processes {
            // A "child" older than its parent points at a reused id.
            if their_parent == Some(parent)
                && created >= parent_created
                && created != 0
                && !found.iter().any(|f| f.0 == pid)
            {
                found.push((pid, created));
            }
        }
        index += 1;
    }
    found.remove(0);
    found.reverse();
    found
}

/// Ends the children (deepest first) and then the process itself.
pub fn terminate_tree(pid: u32, expected: u64) -> Result<TreeResult, Refusal> {
    // Refuse before touching any child if the root itself cannot be ended.
    open_for(pid, expected, PROCESS_TERMINATE)?;
    let mut system = System::new().map_err(|_| Refusal::Denied)?;
    system.refresh_processes(ProcessesToUpdate::All, true);
    let snapshot: Vec<_> = system
        .processes()
        .values()
        .map(|p| {
            let id = p.pid().as_u32();
            let time = open(id, PROCESS_QUERY_LIMITED_INFORMATION).map_or(0, |h| created(&h));
            (id, p.parent().map(|x| x.as_u32()), time)
        })
        .collect();

    let mut result = TreeResult::default();
    for (child, time) in descendants(&snapshot, pid) {
        match terminate(child, time) {
            Ok(()) => result.ended += 1,
            Err(Refusal::Gone) => {}
            Err(_) => result.refused += 1,
        }
    }
    terminate(pid, expected)?;
    result.ended += 1;
    Ok(result)
}

fn read_tuning(handle: &Handle, pid: u32, created: u64) -> Tuning {
    // SAFETY: valid handle.
    let class = unsafe { GetPriorityClass(handle.0) };
    let (mut process, mut system) = (0usize, 0usize);
    // SAFETY: valid handle and output pointers.
    let ok = unsafe { GetProcessAffinityMask(handle.0, &mut process, &mut system) } != 0;
    Tuning {
        pid,
        created,
        priority: PRIORITIES.iter().find(|p| p.1 == class).map(|p| p.0),
        affinity: (ok && process != 0).then_some(process as u64),
    }
}

/// Applies the given values, verifies them and returns what was there before.
pub fn set_tuning(
    pid: u32,
    expected: u64,
    priority: Option<Priority>,
    affinity: Option<u64>,
) -> Result<Tuning, Refusal> {
    let handle = open_for(pid, expected, PROCESS_SET_INFORMATION)?;
    let previous = read_tuning(&handle, pid, expected);
    if let Some(wanted) = priority {
        let class = PRIORITIES
            .iter()
            .find(|p| p.0 == wanted)
            .map_or(NORMAL_PRIORITY_CLASS, |p| p.1);
        // SAFETY: a handle with set-information access.
        if unsafe { SetPriorityClass(handle.0, class) } == 0 {
            return Err(Refusal::Denied);
        }
    }
    if let Some(mask) = affinity {
        // SAFETY: as above. Windows rejects an empty mask or unknown processors.
        if unsafe { SetProcessAffinityMask(handle.0, mask as usize) } == 0 {
            return Err(Refusal::Denied);
        }
    }
    let now = read_tuning(&handle, pid, expected);
    if priority.is_some_and(|p| now.priority != Some(p))
        || affinity.is_some_and(|a| now.affinity != Some(a))
    {
        return Err(Refusal::Denied);
    }
    Ok(previous)
}

/// The executable of a process that is still the one the caller saw.
pub fn executable(pid: u32, expected: u64) -> Result<PathBuf, Refusal> {
    let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok_or(Refusal::Denied)?;
    if created(&handle) != expected {
        return Err(Refusal::Gone);
    }
    image_path(&handle).ok_or(Refusal::Denied)
}

pub struct Processes {
    system: System,
    pdh: Query,
    gpu: GpuCounters,
    versions: HashMap<PathBuf, Version>,
    hot: HashMap<u32, u8>,
    last: Instant,
}

impl Processes {
    pub fn new() -> Result<Self, String> {
        let mut pdh = Query::new().ok_or("performance counters are unavailable")?;
        let gpu = GpuCounters::new(&mut pdh);
        pdh.collect();
        Ok(Self {
            system: System::new().map_err(|e| e.to_string())?,
            pdh,
            gpu,
            versions: HashMap::new(),
            hot: HashMap::new(),
            last: Instant::now(),
        })
    }

    fn refresh(&mut self) {
        let kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_disk_usage()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet);
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    }

    pub fn list(&mut self) -> Vec<Row> {
        self.refresh();
        self.system.refresh_memory();
        self.system.refresh_cpu_usage();
        self.pdh.collect();
        let seconds = self.last.elapsed().as_secs_f64().max(0.1);
        self.last = Instant::now();

        let gpu = self.gpu.processes(&self.pdh);
        let mut connections_by_pid: HashMap<u32, u32> = HashMap::new();
        for connection in connections::list() {
            *connections_by_pid.entry(connection.pid).or_default() += 1;
        }
        let webviews = own_webviews(&self.system);
        let windows = crate::folders::windows().to_string_lossy().to_lowercase();
        let cores = self.system.cpus().len().max(1) as f32;
        let total_memory = self.system.total_memory().max(1);

        let mut hot = HashMap::new();
        let mut rows = Vec::new();
        for process in self.system.processes().values() {
            let pid = process.pid().as_u32();
            if pid == 0 || process.thread_kind().is_some() {
                continue;
            }
            let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION);
            let time = handle.as_ref().map_or(0, created);
            let name = process.name().to_string_lossy().into_owned();
            let path = process.exe().map(Path::to_path_buf);
            let is_critical =
                handle.as_ref().is_some_and(critical) || is_protected_name(&name, path.as_deref());
            let in_windows = path.as_ref().is_some_and(|p| {
                p.to_string_lossy()
                    .to_lowercase()
                    .starts_with(&format!(r"{windows}\"))
            });
            let kind = if is_critical {
                Kind::Critical
            } else if in_windows || path.is_none() {
                Kind::System
            } else {
                Kind::User
            };

            let cpu = process.cpu_usage() / cores;
            let streak = if cpu >= HOT_CPU {
                self.hot.get(&pid).copied().unwrap_or(0).saturating_add(1)
            } else {
                0
            };
            hot.insert(pid, streak);

            let company = path.as_ref().and_then(|p| {
                self.versions
                    .entry(p.clone())
                    .or_insert_with(|| fileinfo::version(p))
                    .company
                    .clone()
            });
            let parent = process.parent().map(|p| p.as_u32()).filter(|parent| {
                // Ignore a parent id that Windows has since given to a newer process.
                let parent_time =
                    open(*parent, PROCESS_QUERY_LIMITED_INFORMATION).map_or(0, |h| created(&h));
                parent_time == 0 || time == 0 || parent_time <= time
            });
            let disk = process.disk_usage();
            rows.push(Row {
                pid,
                parent,
                created: time.to_string(),
                company,
                cpu,
                memory: process.memory(),
                read: (disk.read_bytes as f64 / seconds) as u64,
                write: (disk.written_bytes as f64 / seconds) as u64,
                gpu: gpu.usage.get(&pid).copied(),
                gpu_memory: gpu.memory.get(&pid).copied().unwrap_or(0),
                connections: connections_by_pid.get(&pid).copied().unwrap_or(0),
                kind,
                protected: is_critical
                    || pid == std::process::id()
                    || webviews.contains(&pid)
                    || pid <= 4
                    || time == 0,
                heavy: streak >= HOT_SAMPLES || process.memory() >= total_memory / 4,
                path: path.map(|p| p.display().to_string()),
                name,
            });
        }
        self.hot = hot;
        rows
    }

    pub fn details(&mut self, pid: u32, expected: u64) -> Result<Details, Refusal> {
        let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok_or(Refusal::Denied)?;
        if created(&handle) != expected {
            return Err(Refusal::Gone);
        }
        // Refreshing here would shorten the next interval of the rates, so only do it if needed.
        if self.system.process(sysinfo::Pid::from_u32(pid)).is_none() {
            self.refresh();
        }
        let command = self
            .system
            .process(sysinfo::Pid::from_u32(pid))
            .map(|p| {
                p.cmd()
                    .iter()
                    .map(|a| a.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let path = image_path(&handle);
        let version = path.as_deref().map(fileinfo::version).unwrap_or_default();
        let tuning = read_tuning(&handle, pid, expected);
        Ok(Details {
            command,
            company: version.company,
            description: version.description,
            version: version.version,
            signature: fileinfo::signature(path.as_deref().unwrap_or(Path::new(""))),
            priority: tuning.priority,
            affinity: tuning.affinity.map(|a| a.to_string()),
            processors: self
                .system
                .cpus()
                .len()
                .max(std::thread::available_parallelism().map_or(1, usize::from))
                as u32,
            path: path.map(|p| p.display().to_string()),
        })
    }
}
