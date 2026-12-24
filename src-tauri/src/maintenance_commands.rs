//! Diagnostics (read only) and the closed list of repair tools.
use std::os::windows::process::CommandExt;

use nitido_core::diagnose::{self, Battery, Driver, Network, Volume};
use nitido_core::elevate::{self, Request};
use nitido_core::events::{self, Recurring, Update};
use nitido_core::repair::Repair;
use nitido_core::smart::{self, DiskHealth};
use serde::Serialize;

use crate::commands::{blocking, record, text, windows_folder, Shared};

const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pending_reboot: Vec<&'static str>,
    volumes: Vec<Volume>,
    has_battery: bool,
}

#[tauri::command]
pub async fn maintenance_status() -> Result<Status, String> {
    blocking(|| {
        Ok(Status {
            pending_reboot: diagnose::pending_reboot(),
            volumes: diagnose::volumes(),
            has_battery: diagnose::has_battery(),
        })
    })
    .await
}

#[tauri::command]
pub async fn disk_health() -> Result<Vec<DiskHealth>, String> {
    blocking(|| Ok::<_, String>(smart::disks())).await
}

#[tauri::command]
pub async fn list_drivers() -> Result<Vec<Driver>, String> {
    blocking(diagnose::drivers).await
}

#[tauri::command]
pub async fn recurring_errors() -> Result<Vec<Recurring>, String> {
    blocking(|| Ok(events::errors())).await
}

#[tauri::command]
pub async fn update_history() -> Result<Vec<Update>, String> {
    blocking(|| Ok(events::updates())).await
}

#[tauri::command]
pub async fn network_diagnosis() -> Result<Network, String> {
    blocking(diagnose::network).await
}

#[tauri::command]
pub async fn flush_dns(state: Shared<'_>) -> Result<(), String> {
    let state = state.inner().clone();
    blocking(move || {
        let status = std::process::Command::new(windows_folder()?.join(r"System32\ipconfig.exe"))
            .arg("/flushdns")
            .creation_flags(NO_WINDOW)
            .status()
            .map_err(text)?;
        if !status.success() {
            return Err("ipconfig failed".into());
        }
        record(&state, "maintenance", "flushDns", "", 0, 0, 0)
    })
    .await
}

/// Runs one repair tool elevated, in its own console. Returns its exit code.
#[tauri::command]
pub async fn run_repair(state: Shared<'_>, repair: Repair) -> Result<u32, String> {
    let state = state.inner().clone();
    blocking(move || {
        // Refused here before asking for administrator rights; the elevated copy checks again.
        repair.command(&diagnose::volumes()).map_err(text)?;
        let code = elevate::run_for_code(&Request::Repair(repair.clone())).map_err(text)?;
        let detail = format!("{} {code}", repair.drive());
        record(&state, "maintenance", repair.name(), detail.trim(), 0, 0, 0)?;
        Ok(code)
    })
    .await
}

/// Design and current capacity from the report Windows' own `powercfg` writes.
#[tauri::command]
pub async fn battery_health(state: Shared<'_>) -> Result<Battery, String> {
    let file = state.data.join("battery.xml");
    blocking(move || {
        let status = std::process::Command::new(windows_folder()?.join(r"System32\powercfg.exe"))
            .args(["/batteryreport", "/xml", "/output"])
            .arg(&file)
            .creation_flags(NO_WINDOW)
            .status()
            .map_err(text)?;
        let report = std::fs::read(&file).map_err(text);
        let _ = std::fs::remove_file(&file);
        if !status.success() {
            return Err("powercfg could not create the report".into());
        }
        diagnose::parse_battery(&String::from_utf8_lossy(&report?))
            .ok_or_else(|| "the report holds no battery".into())
    })
    .await
}
