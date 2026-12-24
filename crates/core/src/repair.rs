//! Official repair tools, run by the elevated copy in a console the user can read. The arguments
//! are fixed here: the window chooses which tool, and for volumes a drive letter.
use std::io;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Console::{AllocConsole, GetConsoleWindow, SetConsoleTitleW};
use windows_sys::Win32::System::Restore::{SRSetRestorePointW, RESTOREPOINTINFOW, STATEMGRSTATUS};
use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOW};

use crate::diagnose;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Repair {
    SfcVerify,
    SfcScan,
    DismScan,
    DismRestore,
    /// Online check of an NTFS volume.
    CheckDisk {
        drive: String,
    },
    /// Windows picks TRIM or defragmentation according to the kind of disk.
    Optimize {
        drive: String,
    },
    RestorePoint,
}

impl Repair {
    pub fn name(&self) -> &'static str {
        match self {
            Repair::SfcVerify => "sfcVerify",
            Repair::SfcScan => "sfcScan",
            Repair::DismScan => "dismScan",
            Repair::DismRestore => "dismRestore",
            Repair::CheckDisk { .. } => "checkDisk",
            Repair::Optimize { .. } => "optimize",
            Repair::RestorePoint => "restorePoint",
        }
    }

    pub fn drive(&self) -> &str {
        match self {
            Repair::CheckDisk { drive } | Repair::Optimize { drive } => drive,
            _ => "",
        }
    }

    /// Program in System32 and its arguments. `None` for the restore point, which is a function
    /// call. A drive must be one of the fixed volumes given.
    pub fn command(
        &self,
        volumes: &[diagnose::Volume],
    ) -> io::Result<Option<(&'static str, Vec<String>)>> {
        let volume = |drive: &str| {
            volumes
                .iter()
                .find(|v| v.drive == drive)
                .ok_or_else(|| io::Error::other("unknown volume"))
        };
        let fixed = |program, arguments: &[&str]| {
            Ok(Some((
                program,
                arguments.iter().map(ToString::to_string).collect(),
            )))
        };
        match self {
            Repair::SfcVerify => fixed("sfc.exe", &["/verifyonly"]),
            Repair::SfcScan => fixed("sfc.exe", &["/scannow"]),
            Repair::DismScan => fixed("Dism.exe", &["/Online", "/Cleanup-Image", "/ScanHealth"]),
            Repair::DismRestore => {
                fixed("Dism.exe", &["/Online", "/Cleanup-Image", "/RestoreHealth"])
            }
            Repair::CheckDisk { drive } => {
                if volume(drive)?.file_system != "NTFS" {
                    return Err(io::Error::other("the online check needs NTFS"));
                }
                fixed("chkdsk.exe", &[drive, "/scan"])
            }
            Repair::Optimize { drive } => {
                fixed("defrag.exe", &[&volume(drive)?.drive, "/O", "/U", "/V"])
            }
            // Windows Server has no System Restore.
            Repair::RestorePoint if crate::system::is_server() => Err(io::Error::other(
                "Windows Server does not offer restore points",
            )),
            Repair::RestorePoint => Ok(None),
        }
    }
}

fn restore_point() -> io::Result<()> {
    // SAFETY: plain data structures; the fields used are set below.
    let (mut info, mut status): (RESTOREPOINTINFOW, STATEMGRSTATUS) =
        unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    info.dwEventType = 100; // BEGIN_SYSTEM_CHANGE
    info.dwRestorePtType = 12; // MODIFY_SETTINGS
    let description: Vec<u16> = "Nítido".encode_utf16().chain([0]).collect();
    let mut name = [0u16; 256];
    name[..description.len()].copy_from_slice(&description);
    info.szDescription = name;
    // SAFETY: both structures are valid for the call.
    if unsafe { SRSetRestorePointW(&info, &mut status) } == 0 {
        let code = status.nStatus as i32;
        return Err(io::Error::from_raw_os_error(code));
    }
    Ok(())
}

/// Opens a console, runs the tool in it and waits for the user to read the result.
pub fn run_in_console(repair: &Repair) -> i32 {
    let title: Vec<u16> = "Nítido — mantenimiento".encode_utf16().chain([0]).collect();
    // SAFETY: the process has no console yet; the title is NUL-terminated.
    unsafe {
        AllocConsole();
        SetConsoleTitleW(title.as_ptr());
        ShowWindow(GetConsoleWindow(), SW_SHOW);
    }
    let result = repair.command(&diagnose::volumes()).and_then(|command| {
        let Some((program, arguments)) = command else {
            println!("Creando un punto de restauración… / Creating a restore point…");
            return restore_point().map(|()| 0);
        };
        println!("> {program} {}\n", arguments.join(" "));
        let status = std::process::Command::new(crate::folders::system32().join(program))
            .args(arguments)
            .status()?;
        Ok(status.code().unwrap_or(1))
    });
    let code = result.unwrap_or_else(|error| {
        println!("{error}");
        1
    });
    println!(
        "\nCódigo de salida / Exit code: {code}. Pulsa Intro para cerrar / Press Enter to close."
    );
    let _ = std::io::stdin().read_line(&mut String::new());
    code
}
