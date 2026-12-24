//! Graphics adapters through WDDM (what Task Manager reads) and the GPU performance counters.
use std::collections::HashMap;
use std::ffi::c_void;

use serde::Serialize;
use windows_sys::Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTERINFO,
    D3DKMT_ADAPTERREGISTRYINFO, D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2,
    D3DKMT_NODE_PERFDATA, D3DKMT_QUERYADAPTERINFO, D3DKMT_SEGMENTSIZEINFO,
    KMTQAITYPE_ADAPTERPERFDATA, KMTQAITYPE_ADAPTERREGISTRYINFO, KMTQAITYPE_GETSEGMENTSIZE,
    KMTQAITYPE_NODEPERFDATA, KMTQUERYADAPTERINFOTYPE,
};

use crate::pdh::{Counter, Query};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    /// `None` until two counter samples exist, or if the driver has no counters.
    pub usage: Option<f64>,
    pub dedicated_used: Option<u64>,
    pub dedicated_total: u64,
    pub shared_used: Option<u64>,
    pub shared_total: u64,
    pub temperature: Option<f64>,
    /// Core clock of the first engine node, in hertz.
    pub clock: Option<u64>,
    pub memory_clock: Option<u64>,
}

/// One "GPU Engine" instance, such as `pid_12_luid_0x0_0xA_phys_0_eng_0_engtype_3D`.
#[derive(Debug, PartialEq, Eq)]
pub struct Instance {
    pub pid: Option<u32>,
    pub luid: u64,
    pub engine: String,
}

pub fn parse_instance(name: &str) -> Option<Instance> {
    let pid = name
        .strip_prefix("pid_")
        .and_then(|rest| rest.split('_').next()?.parse().ok());
    let mut parts = name.split("luid_").nth(1)?.split('_');
    let hex = |text: &str| u64::from_str_radix(text.strip_prefix("0x")?, 16).ok();
    let high = hex(parts.next()?)?;
    let low = hex(parts.next()?)?;
    let engine = name.split("engtype_").nth(1).unwrap_or("").to_string();
    Some(Instance {
        pid,
        luid: (high << 32) | low,
        engine,
    })
}

/// Utilization as Task Manager shows it: add the processes of each engine, keep the busiest engine.
pub fn busiest(values: &[(String, f64)]) -> (HashMap<u64, f64>, HashMap<u32, f64>) {
    let mut engines: HashMap<(u64, String), f64> = HashMap::new();
    let mut processes: HashMap<(u32, u64, String), f64> = HashMap::new();
    for (name, value) in values {
        let Some(instance) = parse_instance(name) else {
            continue;
        };
        // Everything after "luid_" identifies one physical engine.
        let engine = name.split("luid_").nth(1).unwrap_or("").to_string();
        *engines.entry((instance.luid, engine.clone())).or_default() += value;
        if let Some(pid) = instance.pid {
            *processes.entry((pid, instance.luid, engine)).or_default() += value;
        }
    }
    let mut adapters: HashMap<u64, f64> = HashMap::new();
    for ((luid, _), value) in engines {
        let best = adapters.entry(luid).or_default();
        *best = best.max(value.min(100.0));
    }
    let mut by_process: HashMap<u32, f64> = HashMap::new();
    for ((pid, _, _), value) in processes {
        let best = by_process.entry(pid).or_default();
        *best = best.max(value.min(100.0));
    }
    (adapters, by_process)
}

fn query<T>(adapter: u32, kind: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
    let mut request = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: kind,
        pPrivateDriverData: std::ptr::from_mut(data).cast::<c_void>(),
        PrivateDriverDataSize: std::mem::size_of::<T>() as u32,
    };
    // SAFETY: the pointer and size describe `data`, which outlives the call.
    unsafe { D3DKMTQueryAdapterInfo(&mut request) >= 0 }
}

struct Adapter {
    luid: u64,
    name: String,
    dedicated_total: u64,
    shared_total: u64,
    temperature: Option<f64>,
    clock: Option<u64>,
    memory_clock: Option<u64>,
}

fn adapters() -> Vec<Adapter> {
    let mut list: [D3DKMT_ADAPTERINFO; 16] =
        // SAFETY: plain data, filled by the enumeration.
        unsafe { std::mem::zeroed() };
    let mut request = D3DKMT_ENUMADAPTERS2 {
        NumAdapters: list.len() as u32,
        pAdapters: list.as_mut_ptr(),
    };
    // SAFETY: `NumAdapters` matches the array length.
    if unsafe { D3DKMTEnumAdapters2(&mut request) } < 0 {
        return Vec::new();
    }

    let mut result: Vec<Adapter> = Vec::new();
    for info in list.iter().take(request.NumAdapters as usize) {
        let handle = info.hAdapter;
        let luid = (u64::from(info.AdapterLuid.HighPart as u32) << 32)
            | u64::from(info.AdapterLuid.LowPart);

        // SAFETY (all four): plain data structures for which zero is a valid value.
        let mut registry: D3DKMT_ADAPTERREGISTRYINFO = unsafe { std::mem::zeroed() };
        let mut segments: D3DKMT_SEGMENTSIZEINFO = unsafe { std::mem::zeroed() };
        let mut perf: D3DKMT_ADAPTER_PERFDATA = unsafe { std::mem::zeroed() };
        let mut node: D3DKMT_NODE_PERFDATA = unsafe { std::mem::zeroed() };

        let name = if query(handle, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut registry) {
            let length = registry
                .AdapterString
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(0);
            String::from_utf16_lossy(&registry.AdapterString[..length])
        } else {
            String::new()
        };
        let has_segments = query(handle, KMTQAITYPE_GETSEGMENTSIZE, &mut segments);
        let has_perf = query(handle, KMTQAITYPE_ADAPTERPERFDATA, &mut perf);
        let has_node = query(handle, KMTQAITYPE_NODEPERFDATA, &mut node);

        let close = D3DKMT_CLOSEADAPTER { hAdapter: handle };
        // SAFETY: closes the handle returned by the enumeration.
        unsafe { D3DKMTCloseAdapter(&close) };

        // The software renderer is not a graphics card.
        if name.is_empty() || name.contains("Basic Render") || result.iter().any(|a| a.luid == luid)
        {
            continue;
        }
        result.push(Adapter {
            luid,
            name,
            dedicated_total: if has_segments {
                segments.DedicatedVideoMemorySize
            } else {
                0
            },
            shared_total: if has_segments {
                segments.SharedSystemMemorySize
            } else {
                0
            },
            // Tenths of a degree; zero means the driver does not report it.
            temperature: (has_perf && perf.Temperature > 0)
                .then(|| f64::from(perf.Temperature) / 10.0),
            memory_clock: (has_perf && perf.MemoryFrequency > 0).then_some(perf.MemoryFrequency),
            clock: (has_node && node.Frequency > 0).then_some(node.Frequency),
        });
    }
    result
}

pub struct GpuCounters {
    engine: Counter,
    dedicated: Counter,
    shared: Counter,
    process_memory: Counter,
}

pub struct ProcessGpu {
    pub usage: HashMap<u32, f64>,
    pub memory: HashMap<u32, u64>,
}

impl GpuCounters {
    pub fn new(pdh: &mut Query) -> Self {
        Self {
            engine: pdh.add(r"\GPU Engine(*)\Utilization Percentage"),
            dedicated: pdh.add(r"\GPU Adapter Memory(*)\Dedicated Usage"),
            shared: pdh.add(r"\GPU Adapter Memory(*)\Shared Usage"),
            process_memory: pdh.add(r"\GPU Process Memory(*)\Dedicated Usage"),
        }
    }

    pub fn adapters(&self, pdh: &Query) -> Vec<Gpu> {
        let engines = pdh.values(self.engine);
        let (usage, _) = busiest(&engines);
        let sum = |counter| {
            let mut totals: HashMap<u64, u64> = HashMap::new();
            for (name, value) in pdh.values(counter) {
                if let Some(instance) = parse_instance(&name) {
                    *totals.entry(instance.luid).or_default() += value as u64;
                }
            }
            totals
        };
        let (dedicated, shared) = (sum(self.dedicated), sum(self.shared));
        adapters()
            .into_iter()
            .map(|a| Gpu {
                // With counters present, an adapter without busy engines is idle, not unknown.
                usage: (!engines.is_empty()).then(|| usage.get(&a.luid).copied().unwrap_or(0.0)),
                dedicated_used: dedicated.get(&a.luid).copied(),
                shared_used: shared.get(&a.luid).copied(),
                name: a.name,
                dedicated_total: a.dedicated_total,
                shared_total: a.shared_total,
                temperature: a.temperature,
                clock: a.clock,
                memory_clock: a.memory_clock,
            })
            .collect()
    }

    pub fn processes(&self, pdh: &Query) -> ProcessGpu {
        let (_, usage) = busiest(&pdh.values(self.engine));
        let mut memory: HashMap<u32, u64> = HashMap::new();
        for (name, value) in pdh.values(self.process_memory) {
            if let Some(pid) = parse_instance(&name).and_then(|i| i.pid) {
                *memory.entry(pid).or_default() += value as u64;
            }
        }
        ProcessGpu { usage, memory }
    }
}
