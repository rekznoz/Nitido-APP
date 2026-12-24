//! Preview first, then delete exactly what was previewed.
use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use serde::Serialize;

use crate::rules::Rule;
use crate::safety::{self, Outcome};

const REPARSE_POINT: u32 = 0x400;

#[derive(Debug, Clone)]
pub struct Found {
    pub root: PathBuf,
    pub path: PathBuf,
    pub size: u64,
    pub modified: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Scan {
    pub files: Vec<Found>,
    pub blocked_by: Option<String>,
}

impl Scan {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct Report {
    pub deleted: u64,
    pub bytes: u64,
    pub skipped: u64,
}

fn filetime(time: SystemTime) -> u64 {
    // 100 ns ticks since 1601, the unit Windows file times use.
    let since_unix = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    116_444_736_000_000_000 + (since_unix.as_nanos() / 100) as u64
}

/// `folders` are the rule's existing folders; `is_running` reports whether a process name is alive.
pub fn scan(
    rule: &Rule,
    folders: &[PathBuf],
    is_running: &dyn Fn(&str) -> bool,
    cancel: &AtomicBool,
) -> Scan {
    if let Some(name) = rule.blocking.iter().find(|n| is_running(n)) {
        return Scan {
            files: Vec::new(),
            blocked_by: Some(name.clone()),
        };
    }
    let newest = filetime(SystemTime::now() - Duration::from_secs(rule.min_age_hours * 3600));
    let matches = |name: &str| {
        let name = name.to_lowercase();
        name.ends_with(&rule.suffix.to_lowercase())
            && (rule.prefixes.is_empty()
                || rule
                    .prefixes
                    .iter()
                    .any(|p| name.starts_with(&p.to_lowercase())))
    };

    let mut files = Vec::new();
    for root in folders {
        if !safety::is_safe_root(root) {
            continue;
        }
        match std::fs::symlink_metadata(root) {
            Ok(m) if m.is_dir() && m.file_attributes() & REPARSE_POINT == 0 => {}
            _ => continue,
        }
        let mut pending = vec![root.clone()];
        while let Some(folder) = pending.pop() {
            if cancel.load(Ordering::Relaxed) {
                return Scan {
                    files,
                    blocked_by: None,
                };
            }
            // A folder that cannot be read is simply not offered for cleaning.
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                if meta.file_attributes() & REPARSE_POINT != 0 {
                    continue;
                }
                if meta.is_dir() {
                    if rule.recursive {
                        pending.push(entry.path());
                    }
                } else if matches(&entry.file_name().to_string_lossy())
                    // Copies and extracted files keep old write times, so creation must be old too.
                    && (rule.min_age_hours == 0
                        || meta.last_write_time().max(meta.creation_time()) <= newest)
                {
                    files.push(Found {
                        root: root.clone(),
                        path: entry.path(),
                        size: meta.file_size(),
                        modified: meta.last_write_time(),
                    });
                }
            }
        }
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.size));
    Scan {
        files,
        blocked_by: None,
    }
}

/// Scans every rule in parallel; `done` is called as each one finishes.
pub fn scan_all(
    rules: &[(&Rule, Vec<PathBuf>)],
    is_running: &(dyn Fn(&str) -> bool + Sync),
    cancel: &AtomicBool,
    done: &(dyn Fn(&str) + Sync),
) -> Vec<Scan> {
    rules
        .par_iter()
        .map(|(rule, folders)| {
            let result = scan(rule, folders, is_running, cancel);
            done(&rule.id);
            result
        })
        .collect()
}

/// Deletes (or, with `dry_run`, only verifies) the previewed files that were not excluded.
pub fn clean(
    rule: &Rule,
    scan: &Scan,
    excluded: &HashSet<usize>,
    dry_run: bool,
    is_running: &dyn Fn(&str) -> bool,
    cancel: &AtomicBool,
) -> Report {
    let mut report = Report::default();
    // The application may have been opened after the preview.
    if rule.blocking.iter().any(|n| is_running(n)) {
        report.skipped = scan.files.len() as u64;
        return report;
    }
    for (index, file) in scan.files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if excluded.contains(&index) {
            continue;
        }
        match safety::delete_file(&file.root, &file.path, file.size, file.modified, !dry_run) {
            Outcome::Deleted => {
                report.deleted += 1;
                report.bytes += file.size;
            }
            _ => report.skipped += 1,
        }
    }
    report
}
