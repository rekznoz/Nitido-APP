//! Detailed readings for the performance page.
use std::time::Instant;

use serde::Serialize;
use sysinfo::{Networks, System};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

use crate::gpu::{Gpu, GpuCounters};
use crate::pdh::{Counter, Query};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cpu {
    pub total: f32,
    pub per_core: Vec<f32>,
    /// Current clock in MHz, derived from the base clock and the performance counter.
    pub mhz: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub committed: u64,
    pub commit_limit: u64,
    pub cached: u64,
    pub swap_total: u64,
    pub swap_used: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalDisk {
    /// Such as "0 C:".
    pub name: String,
    pub read: f64,
    pub write: f64,
    pub active: f64,
    pub latency_ms: f64,
}

#[derive(Serialize)]
pub struct Adapter {
    pub name: String,
    pub download: u64,
    pub upload: u64,
}

#[derive(Serialize)]
pub struct Performance {
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Vec<Gpu>,
    pub disks: Vec<PhysicalDisk>,
    pub network: Vec<Adapter>,
}

struct DiskCounters {
    read: Counter,
    write: Counter,
    idle: Counter,
    latency: Counter,
}

pub struct Sampler {
    system: System,
    networks: Networks,
    pdh: Query,
    gpu: GpuCounters,
    disk: DiskCounters,
    cpu_performance: Counter,
    base_mhz: Option<u32>,
    last: Instant,
}

impl Sampler {
    pub fn new() -> Result<Self, String> {
        let mut pdh = Query::new().ok_or("performance counters are unavailable")?;
        let gpu = GpuCounters::new(&mut pdh);
        let disk = DiskCounters {
            read: pdh.add(r"\PhysicalDisk(*)\Disk Read Bytes/sec"),
            write: pdh.add(r"\PhysicalDisk(*)\Disk Write Bytes/sec"),
            idle: pdh.add(r"\PhysicalDisk(*)\% Idle Time"),
            latency: pdh.add(r"\PhysicalDisk(*)\Avg. Disk sec/Transfer"),
        };
        let cpu_performance = pdh.add(r"\Processor Information(_Total)\% Processor Performance");
        pdh.collect();
        let base_mhz = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
            .and_then(|key| key.get_value("~MHz"))
            .ok();
        Ok(Self {
            system: System::new().map_err(|e| e.to_string())?,
            networks: Networks::new_with_refreshed_list().map_err(|e| e.to_string())?,
            pdh,
            gpu,
            disk,
            cpu_performance,
            base_mhz,
            last: Instant::now(),
        })
    }

    pub fn read(&mut self) -> Performance {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks.refresh(true);
        self.pdh.collect();
        let seconds = self.last.elapsed().as_secs_f64().max(0.1);
        self.last = Instant::now();

        // SAFETY: plain data with its size set as the API requires.
        let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        info.cb = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
        // SAFETY: valid output pointer of the declared size.
        let ok = unsafe { GetPerformanceInfo(&mut info, info.cb) } != 0;
        let pages = |count: usize| {
            if ok {
                count as u64 * info.PageSize as u64
            } else {
                0
            }
        };

        let writes = self.pdh.values(self.disk.write);
        let idle = self.pdh.values(self.disk.idle);
        let latency = self.pdh.values(self.disk.latency);
        let find = |list: &[(String, f64)], name: &str| {
            list.iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| *v)
                .unwrap_or(0.0)
        };
        let mut disks: Vec<PhysicalDisk> = self
            .pdh
            .values(self.disk.read)
            .into_iter()
            .filter(|(name, _)| name != "_Total")
            .map(|(name, read)| PhysicalDisk {
                write: find(&writes, &name),
                active: (100.0 - find(&idle, &name)).clamp(0.0, 100.0),
                latency_ms: find(&latency, &name) * 1000.0,
                read,
                name,
            })
            .collect();
        disks.sort_by(|a, b| a.name.cmp(&b.name));

        let mut network: Vec<Adapter> = self
            .networks
            .iter()
            // Adapters that never moved a byte are inactive virtual ones.
            .filter(|(_, data)| data.total_received() + data.total_transmitted() > 0)
            .map(|(name, data)| Adapter {
                name: name.to_string_lossy().into_owned(),
                download: (data.received() as f64 / seconds) as u64,
                upload: (data.transmitted() as f64 / seconds) as u64,
            })
            .collect();
        network.sort_by(|a, b| a.name.cmp(&b.name));

        Performance {
            cpu: Cpu {
                total: self.system.global_cpu_usage(),
                per_core: self.system.cpus().iter().map(|c| c.usage()).collect(),
                mhz: self
                    .base_mhz
                    .zip(self.pdh.value(self.cpu_performance))
                    .map(|(base, percent)| f64::from(base) * percent / 100.0),
            },
            memory: Memory {
                total: self.system.total_memory(),
                used: self.system.used_memory(),
                available: self.system.available_memory(),
                committed: pages(info.CommitTotal),
                commit_limit: pages(info.CommitLimit),
                cached: pages(info.SystemCache),
                swap_total: self.system.total_swap(),
                swap_used: self.system.used_swap(),
            },
            gpus: self.gpu.adapters(&self.pdh),
            disks,
            network,
        }
    }
}
