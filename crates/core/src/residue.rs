//! What an application may have left behind, for the user to review. Only exact matches of its own
//! name or folder are reported. This module reads; it never removes anything.
use std::path::PathBuf;

use winreg::enums::KEY_READ;
use winreg::RegKey;

use crate::safety;

/// Names too broad to stand for one application.
const SHARED: [&str; 14] = [
    "microsoft",
    "windows",
    "common files",
    "programs",
    "packages",
    "temp",
    "classes",
    "policies",
    "wow6432node",
    "google",
    "adobe",
    "intel",
    "nvidia corporation",
    "amd",
];

fn distinctive(name: &str) -> bool {
    let name = name.trim();
    name.chars().count() >= 4
        && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !name.ends_with('.')
        && !SHARED.contains(&name.to_lowercase().as_str())
}

/// Names an application could have used for its own folder or key: itself, and publisher\itself.
fn names(name: &str, publisher: &str) -> Vec<String> {
    let mut result = Vec::new();
    if distinctive(name) {
        result.push(name.trim().to_string());
        let publisher = publisher.trim();
        if !publisher.is_empty()
            && !publisher.contains(['\\', '/'])
            && !publisher.eq_ignore_ascii_case("microsoft corporation")
        {
            result.push(format!(r"{publisher}\{}", name.trim()));
        }
    }
    result
}

pub struct Uninstalled<'a> {
    pub name: &'a str,
    pub publisher: &'a str,
    pub location: Option<&'a str>,
    /// Install folders of the applications that remain.
    pub others: &'a [PathBuf],
}

/// Existing folders under `bases`, plus the declared install folder, that only this app could own.
pub fn folders(app: &Uninstalled, bases: &[PathBuf]) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = app.location.map(PathBuf::from).into_iter().collect();
    for base in bases {
        candidates.extend(names(app.name, app.publisher).iter().map(|n| base.join(n)));
    }
    let mut result: Vec<PathBuf> = Vec::new();
    for path in candidates {
        let shared_name = path
            .file_name()
            .is_none_or(|n| SHARED.contains(&n.to_string_lossy().to_lowercase().as_str()));
        let used_by_another = app
            .others
            .iter()
            .any(|o| safety::is_within(&path, o) || o == &path || safety::is_within(o, &path));
        let is_base = bases
            .iter()
            .any(|b| b == &path || safety::is_within(&path, b));
        let real = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && !m.is_symlink());
        if real
            && !shared_name
            && !used_by_another
            && !is_base
            && safety::is_safe_root(&path)
            && !result.contains(&path)
        {
            result.push(path);
        }
    }
    result
}

/// Keys below `Software` of the current user that carry the application's name.
pub fn keys(app: &Uninstalled, user: &RegKey) -> Vec<String> {
    names(app.name, app.publisher)
        .into_iter()
        .map(|n| format!(r"Software\{n}"))
        .filter(|path| user.open_subkey_with_flags(path, KEY_READ).is_ok())
        .collect()
}

/// Where applications usually keep their files.
pub fn bases() -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramData"]
        .iter()
        .filter_map(|name| std::env::var_os(name).map(PathBuf::from))
        .chain(dirs::data_local_dir())
        .chain(dirs::data_dir())
        .chain(dirs::data_local_dir().map(|d| d.join("Programs")))
        .collect()
}
