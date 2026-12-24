//! Real readings only: anything unavailable is reported as `None`.
use serde::Serialize;
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub host: String,
    pub windows: String,
    pub edition: String,
    pub build: u32,
    pub cpu: String,
    pub cores: usize,
    pub gpus: Vec<String>,
    pub reboot_pending: bool,
    pub elevated: bool,
    /// Windows Server, where several client features do not exist.
    pub server: bool,
}

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub cpu: f32,
    pub per_core: Vec<f32>,
    pub memory_total: u64,
    pub memory_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub uptime: u64,
    /// Bytes per second since the previous reading.
    pub download: u64,
    pub upload: u64,
    pub battery: Option<u8>,
    pub disks: Vec<Disk>,
    pub processes: Vec<Process>,
}

fn local_machine_string(path: &str, name: &str) -> Option<String> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .ok()?
        .get_value(name)
        .ok()
}

fn gpus() -> Vec<String> {
    let path = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let Ok(class) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path) else {
        return Vec::new();
    };
    let mut names: Vec<String> = class
        .enum_keys()
        .flatten()
        .filter(|k| k.len() == 4 && k.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|k| class.open_subkey(k).ok()?.get_value("DriverDesc").ok())
        .collect();
    names.dedup();
    names
}

fn reboot_pending() -> bool {
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
    ]
    .iter()
    .any(|k| machine.open_subkey(k).is_ok())
}

pub fn is_elevated() -> bool {
    // SAFETY: takes no arguments and only queries the current token.
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// `InstallationType` is "Client", "Server" or "Server Core".
pub fn is_server() -> bool {
    local_machine_string(CURRENT_VERSION, "InstallationType").is_some_and(|t| is_server_type(&t))
}

pub fn is_server_type(installation: &str) -> bool {
    installation.starts_with("Server")
}

/// The registry's `ProductName` still says "Windows 10" on Windows 11, so the build decides.
pub fn windows_name(build: u32, server: bool) -> &'static str {
    match (server, build) {
        (true, 26100..) => "Windows Server 2025",
        (true, 20348..) => "Windows Server 2022",
        (true, _) => "Windows Server",
        (false, 22000..) => "Windows 11",
        (false, _) => "Windows 10",
    }
}

pub fn info() -> SystemInfo {
    let current = CURRENT_VERSION;
    let server = is_server();
    let build: u32 = local_machine_string(current, "CurrentBuildNumber")
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    let system = System::new().ok().map(|mut s| {
        s.refresh_cpu_all();
        s
    });
    let cpus = system.as_ref().map(|s| s.cpus()).unwrap_or_default();
    SystemInfo {
        host: System::host_name().unwrap_or_default(),
        windows: format!(
            "{} {}",
            windows_name(build, server),
            local_machine_string(current, "DisplayVersion").unwrap_or_default()
        ),
        edition: local_machine_string(current, "EditionID").unwrap_or_default(),
        build,
        cpu: cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_default(),
        cores: cpus.len(),
        gpus: gpus(),
        reboot_pending: reboot_pending(),
        elevated: is_elevated(),
        server,
    }
}

pub fn fixed_drives() -> Vec<Disk> {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut drives: Vec<Disk> = disks
        .iter()
        .filter(|d| !d.is_removable())
        .map(|d| Disk {
            mount: d.mount_point().display().to_string(),
            total: d.total_space(),
            free: d.available_space(),
        })
        .collect();
    drives.sort_by(|a, b| a.mount.cmp(&b.mount));
    drives
}

pub fn process_names() -> std::collections::HashMap<u32, String> {
    let Ok(mut system) = System::new() else {
        return Default::default();
    };
    system.refresh_processes(ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .map(|p| (p.pid().as_u32(), p.name().to_string_lossy().into_owned()))
        .collect()
}

/// Whether a process with this executable name is running.
pub fn running_names() -> std::collections::HashSet<String> {
    let Ok(mut system) = System::new() else {
        return Default::default();
    };
    system.refresh_processes(ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

/// Keeps the counters needed to turn two readings into rates.
pub struct Monitor {
    system: System,
    networks: Networks,
    last: std::time::Instant,
}

impl Monitor {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            system: System::new().map_err(|e| e.to_string())?,
            networks: Networks::new_with_refreshed_list().map_err(|e| e.to_string())?,
            last: std::time::Instant::now(),
        })
    }

    pub fn read(&mut self) -> Metrics {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.networks.refresh(true);
        let seconds = self.last.elapsed().as_secs_f64().max(0.1);
        self.last = std::time::Instant::now();

        let cores = self.system.cpus().len().max(1) as f32;
        let mut processes: Vec<Process> = self
            .system
            .processes()
            .values()
            .filter(|p| p.thread_kind().is_none() && p.pid().as_u32() != 0)
            .map(|p| Process {
                pid: p.pid().as_u32(),
                name: p.name().to_string_lossy().into_owned(),
                cpu: p.cpu_usage() / cores,
                memory: p.memory(),
            })
            .collect();
        processes.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        processes.truncate(8);

        let mut power = SYSTEM_POWER_STATUS {
            ACLineStatus: 0,
            BatteryFlag: 0,
            BatteryLifePercent: 0,
            SystemStatusFlag: 0,
            BatteryLifeTime: 0,
            BatteryFullLifeTime: 0,
        };
        // SAFETY: valid output pointer.
        let has_power = unsafe { GetSystemPowerStatus(&mut power) } != 0;
        // Flag 128 means "no system battery"; 255 means unknown.
        let battery =
            (has_power && power.BatteryFlag & 128 == 0 && power.BatteryLifePercent <= 100)
                .then_some(power.BatteryLifePercent);

        Metrics {
            cpu: self.system.global_cpu_usage(),
            per_core: self.system.cpus().iter().map(|c| c.usage()).collect(),
            memory_total: self.system.total_memory(),
            memory_used: self.system.used_memory(),
            swap_total: self.system.total_swap(),
            swap_used: self.system.used_swap(),
            uptime: System::uptime().unwrap_or(0),
            download: (self.networks.values().map(|n| n.received()).sum::<u64>() as f64 / seconds)
                as u64,
            upload: (self.networks.values().map(|n| n.transmitted()).sum::<u64>() as f64 / seconds)
                as u64,
            battery,
            disks: fixed_drives(),
            processes,
        }
    }
}
