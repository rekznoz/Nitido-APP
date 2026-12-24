//! Disk health read straight from the drives: SMART for SATA, the health log for NVMe, and the
//! temperature Windows offers. Every request is a query on a handle opened without read or write
//! access, so it needs no administrator rights and cannot change anything on the disk.
use serde::Serialize;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetLogicalDrives, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const QUERY_PROPERTY: u32 = 0x002D_1400;
const PREDICT_FAILURE: u32 = 0x002D_1100;
const DISK_EXTENTS: u32 = 0x0056_0000;
const DRIVE_GEOMETRY_EX: u32 = 0x0007_00A0;

const DEVICE_PROPERTY: u32 = 0;
const SEEK_PENALTY_PROPERTY: u32 = 7;
const PROTOCOL_PROPERTY: u32 = 50;
const TEMPERATURE_PROPERTY: u32 = 52;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Attribute {
    pub id: u8,
    /// Normalized by the maker; higher is better.
    pub value: u8,
    pub worst: u8,
    pub raw: u64,
}

/// Something worth telling about a disk. The code is translated by the interface.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub count: u64,
    /// Whether data may already be at risk, as opposed to something to keep an eye on.
    pub serious: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub temperature: Option<i32>,
    pub hours: Option<u64>,
    pub power_cycles: Option<u64>,
    /// Percentage of its rated writes an SSD has left, as its maker reports it.
    pub life_left: Option<u8>,
    pub findings: Vec<Finding>,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskHealth {
    pub name: String,
    pub bus: &'static str,
    /// "ssd", "hdd" or "unknown".
    pub media: &'static str,
    pub bytes: u64,
    pub letters: Vec<String>,
    /// "good", "watch", "risk", or "unknown" when the drive gives no health data.
    pub verdict: &'static str,
    #[serde(flatten)]
    pub health: Health,
}

fn finding(findings: &mut Vec<Finding>, code: &'static str, count: u64, serious: bool) {
    if count > 0 {
        findings.push(Finding {
            code,
            count,
            serious,
        });
    }
}

/// The 30 twelve-byte entries of the SMART data block, after its two-byte version.
pub fn attributes(data: &[u8]) -> Vec<Attribute> {
    data.get(2..)
        .unwrap_or_default()
        .as_chunks::<12>()
        .0
        .iter()
        .take(30)
        .filter(|entry| entry[0] != 0)
        .map(|entry| Attribute {
            id: entry[0],
            value: entry[3],
            worst: entry[4],
            raw: entry[5..11]
                .iter()
                .rev()
                .fold(0, |total, &b| total << 8 | u64::from(b)),
        })
        .collect()
}

/// Reads only the attributes whose meaning is the same across makers.
pub fn from_attributes(
    attributes: Vec<Attribute>,
    rotating: bool,
    predicted_failure: bool,
) -> Health {
    let get = |id| attributes.iter().find(|a| a.id == id);
    // Some makers pack other data in the high bytes.
    let count = |id| get(id).map_or(0, |a| a.raw & 0xFFFF_FFFF);
    let mut findings = Vec::new();
    finding(
        &mut findings,
        "predicted",
        u64::from(predicted_failure),
        true,
    );
    finding(&mut findings, "pending", count(197), true);
    finding(&mut findings, "uncorrectable", count(198), true);
    finding(&mut findings, "reallocated", count(5), false);
    if rotating {
        finding(&mut findings, "cable", count(199), false);
        // Laptop drives are usually rated for 300 000 to 600 000 head parkings.
        finding(
            &mut findings,
            "parking",
            count(193).saturating_sub(600_000).min(1) * count(193),
            false,
        );
    }
    Health {
        temperature: get(194)
            .map(|a| i32::from(a.raw as u8))
            .filter(|t| (1..100).contains(t)),
        hours: get(9).map(|a| a.raw & 0xFFFF_FFFF),
        power_cycles: get(12).map(|a| a.raw & 0xFFFF_FFFF),
        life_left: get(231)
            .filter(|a| !rotating && (1..=100).contains(&a.value))
            .map(|a| a.value),
        findings,
        attributes,
    }
}

/// The NVMe health information log (512 bytes).
pub fn from_nvme_log(log: &[u8]) -> Option<Health> {
    if log.len() < 176 {
        return None;
    }
    // Counters are 128 bits wide; the low 64 are far more than any drive reaches.
    let counter = |at: usize| u64::from_le_bytes(log[at..at + 8].try_into().unwrap_or_default());
    let kelvin = i32::from(u16::from_le_bytes([log[1], log[2]]));
    let mut findings = Vec::new();
    finding(&mut findings, "critical", u64::from(log[0] != 0), true);
    finding(&mut findings, "spare", u64::from(log[3] < log[4]), true);
    finding(&mut findings, "media", counter(160), false);
    finding(&mut findings, "worn", u64::from(log[5] >= 100), false);
    Some(Health {
        temperature: (kelvin > 273 && kelvin < 373).then(|| kelvin - 273),
        hours: Some(counter(128)),
        power_cycles: Some(counter(112)),
        life_left: Some(100u8.saturating_sub(log[5])),
        findings,
        attributes: Vec::new(),
    })
}

pub fn verdict(health: &Health, has_data: bool) -> &'static str {
    if health.findings.iter().any(|f| f.serious) {
        "risk"
    } else if !health.findings.is_empty() {
        "watch"
    } else if has_data {
        "good"
    } else {
        "unknown"
    }
}

struct Device(HANDLE);

impl Device {
    /// Opens for queries only: no read or write access is requested.
    fn open(path: &str) -> Option<Self> {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // SAFETY: a null-terminated path; the handle is closed on drop.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        (handle != INVALID_HANDLE_VALUE).then_some(Self(handle))
    }

    fn control(&self, code: u32, input: &[u8], size: usize) -> Option<Vec<u8>> {
        let mut output = vec![0u8; size];
        let mut returned = 0;
        // SAFETY: both buffers are valid for the lengths passed; the call is synchronous.
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                code,
                input.as_ptr().cast(),
                input.len() as u32,
                output.as_mut_ptr().cast(),
                size as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then(|| {
            output.truncate(returned as usize);
            output
        })
    }

    /// `STORAGE_PROPERTY_QUERY` for a standard query.
    fn property(&self, id: u32, size: usize) -> Option<Vec<u8>> {
        let mut query = [0u8; 12];
        query[..4].copy_from_slice(&id.to_le_bytes());
        self.control(QUERY_PROPERTY, &query, size)
    }

    fn nvme_health(&self) -> Option<Vec<u8>> {
        // Property id, query type, then STORAGE_PROTOCOL_SPECIFIC_DATA and room for the log.
        let mut query = vec![0u8; 8 + 40 + 512];
        for (at, value) in [
            (0, PROTOCOL_PROPERTY),
            (8, 3),       // ProtocolTypeNvme
            (12, 2),      // NVMeDataTypeLogPage
            (16, 2),      // health information log
            (24, 40),     // data offset
            (28, 512u32), // data length
        ] {
            query[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let output = self.control(QUERY_PROPERTY, &query, query.len())?;
        output.get(48..560).map(<[u8]>::to_vec)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the handle returned by CreateFileW, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap_or_default()))
}

/// Drive letters by physical disk number. A volume spanning several disks is listed on each.
fn letters() -> Vec<(u32, String)> {
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let letter = char::from(b'A' + i as u8);
            let volume = Device::open(&format!(r"\\.\{letter}:"))?;
            // VOLUME_DISK_EXTENTS: a count, then 24 bytes per extent starting with the disk number.
            let extents = volume.control(DISK_EXTENTS, &[], 8 + 24 * 32)?;
            let count = u32_at(&extents, 0)? as usize;
            Some(
                (0..count.min(32))
                    .filter_map(|n| u32_at(&extents, 8 + 24 * n))
                    .map(|disk| (disk, format!("{letter}:")))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect()
}

fn read(number: u32, letters: &[(u32, String)]) -> Option<DiskHealth> {
    let device = Device::open(&format!(r"\\.\PhysicalDrive{number}"))?;
    let descriptor = device.property(DEVICE_PROPERTY, 1024)?;
    let text = |offset_at| {
        let start = u32_at(&descriptor, offset_at).unwrap_or(0) as usize;
        let bytes = descriptor.get(start..).filter(|_| start > 0)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Some(String::from_utf8_lossy(&bytes[..end]).trim().to_owned())
    };
    let name = [text(12), text(16)]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let bus = match u32_at(&descriptor, 28).unwrap_or(0) {
        7 => "usb",
        11 => "sata",
        17 => "nvme",
        _ => "other",
    };
    let media = match device
        .property(SEEK_PENALTY_PROPERTY, 12)
        .and_then(|d| d.get(8).copied())
    {
        Some(0) => "ssd",
        Some(_) => "hdd",
        None if bus == "nvme" => "ssd",
        None => "unknown",
    };
    let bytes = device
        .control(DRIVE_GEOMETRY_EX, &[], 256)
        .and_then(|g| {
            g.get(24..32)
                .map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
        })
        .unwrap_or(0);

    let health = if bus == "nvme" {
        device.nvme_health().and_then(|log| from_nvme_log(&log))
    } else {
        device
            .control(PREDICT_FAILURE, &[], 516)
            .filter(|data| data.len() == 516)
            .map(|data| {
                let predicted = u32_at(&data, 0) != Some(0);
                from_attributes(attributes(&data[4..]), media == "hdd", predicted)
            })
    };
    let has_data = health.is_some();
    let mut health = health.unwrap_or_default();
    // A reading Windows offers directly is preferred to the maker's attribute.
    if let Some(t) = device.property(TEMPERATURE_PROPERTY, 512) {
        let count = t
            .get(12..14)
            .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        if let Some(celsius) = t.get(26..28).map(|b| i16::from_le_bytes([b[0], b[1]])) {
            if count > 0 && (1..100).contains(&celsius) {
                health.temperature = Some(celsius.into());
            }
        }
    }

    Some(DiskHealth {
        name,
        bus,
        media,
        bytes,
        letters: letters
            .iter()
            .filter(|(disk, _)| *disk == number)
            .map(|(_, l)| l.clone())
            .collect(),
        verdict: verdict(&health, has_data),
        health,
    })
}

/// Every physical disk that answers.
pub fn disks() -> Vec<DiskHealth> {
    let letters = letters();
    (0..32).filter_map(|n| read(n, &letters)).collect()
}
