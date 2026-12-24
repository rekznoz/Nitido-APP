//! Read-only diagnostics. Nothing here changes the computer.
use std::net::{Ipv4Addr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde::Serialize;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE};
use winreg::RegKey;

use crate::wmi;

/// Reasons Windows gives for needing a restart.
pub fn pending_reboot() -> Vec<&'static str> {
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    let open = |path: &str| machine.open_subkey_with_flags(path, KEY_QUERY_VALUE);
    let mut reasons = Vec::new();
    if open(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending")
        .is_ok()
    {
        reasons.push("servicing");
    }
    if open(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired")
        .is_ok()
    {
        reasons.push("update");
    }
    let renames = open(r"SYSTEM\CurrentControlSet\Control\Session Manager")
        .and_then(|k| k.get_raw_value("PendingFileRenameOperations"));
    if renames.is_ok_and(|v| v.bytes.iter().any(|&b| b != 0)) {
        reasons.push("files");
    }
    reasons
}

#[derive(Debug, Clone, Serialize)]
pub struct Volume {
    /// Drive letter with colon.
    pub drive: String,
    pub file_system: String,
}

/// Fixed local volumes.
pub fn volumes() -> Vec<Volume> {
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let drive = format!("{}:", char::from(b'A' + i));
            let root: Vec<u16> = format!("{drive}\\").encode_utf16().chain([0]).collect();
            // SAFETY: NUL-terminated root path. 3 is DRIVE_FIXED.
            if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
                return None;
            }
            let mut name = [0u16; 32];
            // SAFETY: the buffer length is passed; unused outputs are null.
            let ok = unsafe {
                GetVolumeInformationW(
                    root.as_ptr(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    name.as_mut_ptr(),
                    name.len() as u32,
                )
            };
            let length = name.iter().position(|&c| c == 0).unwrap_or(0);
            (ok != 0).then(|| Volume {
                drive,
                file_system: String::from_utf16_lossy(&name[..length]),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct Disk {
    pub name: String,
    /// "ssd", "hdd" or "unknown".
    pub media: &'static str,
    /// "healthy", "warning", "unhealthy" or "unknown", as Windows reports it.
    pub health: &'static str,
    pub bytes: u64,
}

pub fn disks() -> Result<Vec<Disk>, String> {
    let rows = wmi::query(
        r"ROOT\Microsoft\Windows\Storage",
        "SELECT FriendlyName, MediaType, HealthStatus, Size FROM MSFT_PhysicalDisk",
        &["FriendlyName", "MediaType", "HealthStatus", "Size"],
    )
    .map_err(|e| e.message())?;
    Ok(rows
        .into_iter()
        .map(|r| Disk {
            name: r["FriendlyName"].clone(),
            media: match r["MediaType"].as_str() {
                "3" => "hdd",
                "4" => "ssd",
                _ => "unknown",
            },
            health: match r["HealthStatus"].as_str() {
                "0" => "healthy",
                "1" => "warning",
                "2" => "unhealthy",
                _ => "unknown",
            },
            bytes: r["Size"].parse().unwrap_or(0),
        })
        .collect())
}

#[derive(Debug, Clone, Serialize)]
pub struct Driver {
    pub device: String,
    pub vendor: String,
    pub version: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub signed: bool,
    /// Device Manager error code; 0 when the device works.
    pub problem: u32,
}

/// `20060621000000.******+***` to `2006-06-21`.
pub fn cim_date(text: &str) -> String {
    match (text.get(..4), text.get(4..6), text.get(6..8)) {
        (Some(y), Some(m), Some(d)) => format!("{y}-{m}-{d}"),
        _ => String::new(),
    }
}

/// Devices with a problem first, then every installed driver.
pub fn drivers() -> Result<Vec<Driver>, String> {
    let problems = wmi::query(
        r"ROOT\CIMV2",
        "SELECT Name, DeviceID, Manufacturer, ConfigManagerErrorCode FROM Win32_PnPEntity \
         WHERE ConfigManagerErrorCode <> 0",
        &["Name", "DeviceID", "Manufacturer", "ConfigManagerErrorCode"],
    )
    .map_err(|e| e.message())?;
    let installed = wmi::query(
        r"ROOT\CIMV2",
        "SELECT DeviceName, Manufacturer, DriverVersion, DriverDate, IsSigned \
         FROM Win32_PnPSignedDriver",
        &[
            "DeviceName",
            "Manufacturer",
            "DriverVersion",
            "DriverDate",
            "IsSigned",
        ],
    )
    .map_err(|e| e.message())?;
    let mut result: Vec<Driver> = problems
        .into_iter()
        .map(|r| Driver {
            // Devices without a driver often have no name, only a hardware id.
            device: if r["Name"].is_empty() {
                r["DeviceID"].clone()
            } else {
                r["Name"].clone()
            },
            vendor: r["Manufacturer"].clone(),
            version: String::new(),
            date: String::new(),
            signed: true,
            problem: r["ConfigManagerErrorCode"].parse().unwrap_or(0),
        })
        .collect();
    let mut rest: Vec<Driver> = installed
        .into_iter()
        .filter(|r| !r["DeviceName"].is_empty())
        .map(|r| Driver {
            device: r["DeviceName"].clone(),
            vendor: r["Manufacturer"].clone(),
            version: r["DriverVersion"].clone(),
            date: cim_date(&r["DriverDate"]),
            signed: !matches!(r["IsSigned"].as_str(), "0" | "FALSE" | "False" | "false"),
            problem: 0,
        })
        .collect();
    rest.sort_by_key(|d| d.device.to_lowercase());
    result.extend(rest);
    Ok(result)
}

#[derive(Debug, Clone, Serialize)]
pub struct Adapter {
    pub name: String,
    pub addresses: String,
    pub gateway: String,
    pub dns: String,
    /// Round trip to the gateway; `None` when it did not answer (some ignore ping).
    pub gateway_ms: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Network {
    pub adapters: Vec<Adapter>,
    pub resolves: bool,
    pub connects: bool,
}

/// The address Windows itself uses to check for Internet access.
const PROBE: &str = "www.msftconnecttest.com";

fn ping(address: Ipv4Addr) -> Option<u32> {
    // SAFETY: the handle is closed below.
    let handle = unsafe { IcmpCreateFile() };
    if handle as isize == -1 {
        return None;
    }
    let data = [0u8; 8];
    let mut reply = vec![0u64; 16];
    // SAFETY: buffers with their sizes; the reply buffer holds a reply plus the echoed data.
    let replies = unsafe {
        IcmpSendEcho(
            handle,
            u32::from_ne_bytes(address.octets()),
            data.as_ptr().cast(),
            data.len() as u16,
            std::ptr::null(),
            reply.as_mut_ptr().cast(),
            (reply.len() * 8) as u32,
            1500,
        )
    };
    // SAFETY: a valid handle, closed once.
    unsafe { IcmpCloseHandle(handle) };
    // SAFETY: at least one reply was written at the start of the aligned buffer.
    let first = (replies > 0).then(|| unsafe { &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>() })?;
    (first.Status == 0).then_some(first.RoundTripTime)
}

/// Contacts the gateway and Microsoft's connectivity test host. Only on the user's request.
pub fn network() -> Result<Network, String> {
    let adapters = wmi::query(
        r"ROOT\CIMV2",
        "SELECT Description, IPAddress, DefaultIPGateway, DNSServerSearchOrder \
         FROM Win32_NetworkAdapterConfiguration WHERE IPEnabled = TRUE",
        &[
            "Description",
            "IPAddress",
            "DefaultIPGateway",
            "DNSServerSearchOrder",
        ],
    )
    .map_err(|e| e.message())?
    .into_iter()
    .map(|r| Adapter {
        name: r["Description"].clone(),
        addresses: r["IPAddress"].clone(),
        gateway: r["DefaultIPGateway"].clone(),
        dns: r["DNSServerSearchOrder"].clone(),
        gateway_ms: r["DefaultIPGateway"]
            .split("; ")
            .find_map(|g| g.parse().ok())
            .and_then(ping),
    })
    .collect();
    let address = (PROBE, 80)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next());
    Ok(Network {
        adapters,
        resolves: address.is_some(),
        connects: address
            .is_some_and(|a| TcpStream::connect_timeout(&a, Duration::from_secs(4)).is_ok()),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Battery {
    pub design: u64,
    pub full: u64,
    pub cycles: Option<u64>,
}

/// Reads the XML that `powercfg /batteryreport /xml` writes.
pub fn parse_battery(xml: &str) -> Option<Battery> {
    let number = |tag: &str| {
        let start = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
        xml[start..].split('<').next()?.trim().parse::<u64>().ok()
    };
    Some(Battery {
        design: number("DesignCapacity").filter(|&d| d > 0)?,
        full: number("FullChargeCapacity")?,
        cycles: number("CycleCount").filter(|&c| c > 0),
    })
}

pub fn has_battery() -> bool {
    wmi::query(r"ROOT\CIMV2", "SELECT Name FROM Win32_Battery", &["Name"])
        .is_ok_and(|rows| !rows.is_empty())
}
