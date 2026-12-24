//! Installed applications (classic programs from the registry and Store packages) and their removal
//! through their own uninstaller or the package manager.
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use windows::core::HSTRING;
use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::{DeploymentOptions, PackageManager};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::WaitForSingleObject;
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

use crate::autostart::executable_of;
use crate::bloat::{self, Advice};
use crate::com::Com;
use crate::storage::{csv_field, date};

pub const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

/// Store packages other things depend on. System-signed and framework packages are protected too.
const ESSENTIAL: [&str; 9] = [
    "Microsoft.WindowsStore",
    "Microsoft.StorePurchaseApp",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.SecHealthUI",
    "Microsoft.VCLibs",
    "Microsoft.UI.Xaml",
    "Microsoft.NET.",
    "Microsoft.WindowsAppRuntime",
    "Microsoft.Services.Store",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Installed for this user only.
    User,
    Machine,
    Machine32,
    Store,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    /// Registry key name, or full package name.
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// Bytes, when the installer declared it.
    pub size: Option<u64>,
    pub location: Option<String>,
    /// `YYYY-MM-DD`
    pub installed: Option<String>,
    pub origin: Origin,
    pub msi: bool,
    /// Package family of a Store app.
    pub family: Option<String>,
    pub protected: bool,
    pub removable: bool,
    /// The uninstaller it declares no longer exists: an unfinished or broken installation.
    pub broken: bool,
    pub advice: Option<Advice>,
    /// Uninstall command of a classic program; package name of a Store app.
    #[serde(skip)]
    pub uninstall: String,
}

fn text(key: &RegKey, name: &str) -> String {
    key.get_value::<String, _>(name)
        .map(|v| v.trim_matches(char::from(0)).trim().to_string())
        .unwrap_or_default()
}

fn flag(key: &RegKey, name: &str) -> bool {
    key.get_value::<u32, _>(name).is_ok_and(|v| v == 1)
}

fn is_product_code(id: &str) -> bool {
    id.len() == 38
        && id.starts_with('{')
        && id.ends_with('}')
        && id[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Program and arguments that uninstall a classic application, without going through a shell.
pub fn uninstall_command(
    id: &str,
    msi: bool,
    uninstall: &str,
    system32: &Path,
) -> Option<(PathBuf, String)> {
    if msi && is_product_code(id) {
        return Some((system32.join("msiexec.exe"), format!("/x {id}")));
    }
    let program = executable_of(uninstall)?;
    // The arguments are whatever follows the program in the original text.
    let trimmed = uninstall.trim();
    let arguments = if let Some(quoted) = trimmed.strip_prefix('"') {
        quoted.split_once('"').map_or("", |(_, rest)| rest)
    } else {
        match trimmed.to_ascii_lowercase().find(".exe") {
            Some(at) => &trimmed[at + 4..],
            None => "",
        }
    };
    let bare = program.to_string_lossy().to_lowercase();
    let program = match bare.as_str() {
        "msiexec.exe" | "msiexec" => system32.join("msiexec.exe"),
        "rundll32.exe" | "rundll32" => system32.join("rundll32.exe"),
        _ => program,
    };
    program
        .is_absolute()
        .then(|| (program, arguments.trim().to_string()))
}

/// Classic programs registered under one hive's uninstall key.
pub fn from_registry(root: &RegKey, path: &str, origin: Origin) -> Vec<App> {
    let Ok(list) = root.open_subkey_with_flags(path, KEY_READ) else {
        return Vec::new();
    };
    let system32 = crate::folders::system32();
    let mut apps = Vec::new();
    for id in list.enum_keys().flatten() {
        let Ok(key) = list.open_subkey_with_flags(&id, KEY_READ) else {
            continue;
        };
        let name = text(&key, "DisplayName");
        // Components, patches and updates belong to another entry.
        if name.is_empty()
            || flag(&key, "SystemComponent")
            || !text(&key, "ParentKeyName").is_empty()
            || text(&key, "ReleaseType").contains("Update")
        {
            continue;
        }
        let msi = flag(&key, "WindowsInstaller");
        let uninstall = text(&key, "UninstallString");
        let command = uninstall_command(&id, msi, &uninstall, &system32);
        let location = Some(text(&key, "InstallLocation").trim_matches('"').to_string())
            .filter(|l| !l.is_empty());
        let installed = Some(text(&key, "InstallDate"))
            .filter(|d| d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()))
            .map(|d| format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]));
        let no_remove = flag(&key, "NoRemove");
        apps.push(App {
            publisher: text(&key, "Publisher"),
            version: text(&key, "DisplayVersion"),
            size: key
                .get_value::<u32, _>("EstimatedSize")
                .ok()
                .map(|kb| u64::from(kb) * 1024),
            location,
            installed,
            origin,
            msi,
            family: None,
            protected: no_remove,
            removable: !no_remove && command.is_some(),
            broken: command.as_ref().is_some_and(|(p, _)| !p.exists()),
            advice: None,
            uninstall,
            id,
            name,
        });
    }
    apps
}

fn package_app(package: &Package) -> windows::core::Result<Option<App>> {
    if package.IsFramework()? || package.IsResourcePackage()? {
        return Ok(None);
    }
    let id = package.Id()?;
    let name = id.Name()?.to_string();
    let version = id.Version()?;
    let system = package.SignatureKind()? == PackageSignatureKind::System;
    let protected = system || ESSENTIAL.iter().any(|e| name.starts_with(e));
    let display = package
        .DisplayName()
        .map(|d| d.to_string())
        .ok()
        .filter(|d| !d.is_empty() && !d.starts_with("ms-resource:"))
        .unwrap_or_else(|| name.clone());
    // Windows parts without a name of their own are noise in a list of applications.
    if system && display == name {
        return Ok(None);
    }
    let installed = package.InstalledDate().ok().map(|d| {
        date((d.UniversalTime as u64).saturating_sub(116_444_736_000_000_000) / 10_000_000)
    });
    Ok(Some(App {
        id: id.FullName()?.to_string(),
        name: display,
        publisher: package
            .PublisherDisplayName()
            .map(|p| p.to_string())
            .unwrap_or_default(),
        version: format!(
            "{}.{}.{}.{}",
            version.Major, version.Minor, version.Build, version.Revision
        ),
        size: None,
        location: package.InstalledPath().map(|p| p.to_string()).ok(),
        installed,
        origin: Origin::Store,
        msi: false,
        family: Some(id.FamilyName()?.to_string()),
        protected,
        removable: !protected,
        broken: false,
        advice: None,
        uninstall: name,
    }))
}

/// Store applications of the current user.
pub fn packages() -> windows::core::Result<Vec<App>> {
    let _com = Com::start();
    let manager = PackageManager::new()?;
    let mut apps = Vec::new();
    for package in manager.FindPackagesByUserSecurityId(&HSTRING::new())? {
        // A package that cannot be described is left out of the list.
        if let Ok(Some(app)) = package_app(&package) {
            apps.push(app);
        }
    }
    Ok(apps)
}

pub fn classic() -> Vec<App> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut apps = from_registry(&user, UNINSTALL, Origin::User);
    apps.extend(from_registry(&machine, UNINSTALL, Origin::Machine));
    apps.extend(from_registry(&machine, UNINSTALL_32, Origin::Machine32));
    apps
}

/// Everything installed, with what the reviewed catalog says about each one.
pub fn list() -> Vec<App> {
    let mut apps = classic();
    apps.extend(packages().unwrap_or_default());
    let catalog = bloat::built_in();
    for app in &mut apps {
        let store = app.origin == Origin::Store;
        let package = if store { &app.uninstall } else { "" };
        app.advice = catalog.advise(store, package, &app.name);
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// Whether the application is still registered.
pub fn still_installed(app: &App) -> bool {
    match app.origin {
        Origin::Store => packages().is_ok_and(|all| all.iter().any(|p| p.id == app.id)),
        _ => classic()
            .iter()
            .any(|a| a.id == app.id && a.origin == app.origin),
    }
}

/// Starts the program's official uninstaller and waits for that process to end. Windows asks for
/// administrator rights if the uninstaller needs them.
fn run_uninstaller(program: &Path, arguments: &str) -> io::Result<()> {
    let _com = Com::start();
    let file: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    let parameters: Vec<u16> = arguments.encode_utf16().chain([0]).collect();
    // SAFETY: plain data structure; the fields used are set below.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: the strings outlive the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if !info.hProcess.is_null() {
        // SAFETY: a process handle returned above, closed once. Half an hour at most.
        unsafe {
            WaitForSingleObject(info.hProcess, 30 * 60 * 1000);
            CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

/// Callers must have shown the user what will be removed and received a confirmation.
pub fn uninstall(app: &App) -> io::Result<()> {
    if !app.removable {
        return Err(io::Error::other("this application is protected"));
    }
    if app.origin == Origin::Store {
        let _com = Com::start();
        let remove = || -> windows::core::Result<()> {
            PackageManager::new()?
                .RemovePackageAsync(&HSTRING::from(&app.id))?
                .join()?;
            Ok(())
        };
        return remove().map_err(|e| io::Error::other(e.message()));
    }
    let (program, arguments) = uninstall_command(
        &app.id,
        app.msi,
        &app.uninstall,
        &crate::folders::system32(),
    )
    .filter(|(p, _)| p.is_file())
    .ok_or_else(|| io::Error::other("the uninstaller does not exist"))?;
    run_uninstaller(&program, &arguments)
}

/// Registers again a package that is still on disk (provisioned or installed for another user).
pub fn reinstall(family: &str) -> io::Result<()> {
    let _com = Com::start();
    let register = || -> windows::core::Result<()> {
        PackageManager::new()?
            .RegisterPackageByFamilyNameAndOptionalPackagesAsync(
                &HSTRING::from(family),
                None,
                DeploymentOptions::None,
                None,
                None,
            )?
            .join()?;
        Ok(())
    };
    register().map_err(|e| io::Error::other(e.message()))
}

pub fn to_csv(apps: &[App]) -> String {
    let mut text = String::from("name,publisher,version,bytes,installed,origin,location\r\n");
    for app in apps {
        let fields = [
            csv_field(&app.name),
            csv_field(&app.publisher),
            csv_field(&app.version),
            app.size.map_or(String::new(), |s| s.to_string()),
            app.installed.clone().unwrap_or_default(),
            format!("{:?}", app.origin).to_lowercase(),
            csv_field(app.location.as_deref().unwrap_or("")),
        ];
        text.push_str(&fields.join(","));
        text.push_str("\r\n");
    }
    text
}
