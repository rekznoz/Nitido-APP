//! Identical files by size and SHA-256, and their removal to the Recycle Bin.
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rayon::prelude::*;
use serde::Serialize;
use windows_sys::Win32::Security::Cryptography::{
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE,
    BCRYPT_SHA256_ALG_HANDLE,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
};

use crate::recycle;
use crate::storage::{Analysis, Entry};

const SAMPLE: u64 = 64 * 1024;
pub type Digest = [u8; 32];

struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    fn new() -> Option<Self> {
        let mut handle = std::ptr::null_mut();
        // SAFETY: the pseudo-handle selects SHA-256; Windows allocates the hash object.
        let status = unsafe {
            BCryptCreateHash(
                BCRYPT_SHA256_ALG_HANDLE,
                &mut handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
                0,
                0,
            )
        };
        (status == 0).then_some(Self(handle))
    }

    fn update(&mut self, data: &[u8]) -> bool {
        // SAFETY: valid hash handle and a buffer of the length passed.
        unsafe { BCryptHashData(self.0, data.as_ptr(), data.len() as u32, 0) == 0 }
    }

    fn finish(self) -> Option<Digest> {
        let mut digest = [0u8; 32];
        // SAFETY: valid handle and a 32-byte output, the size of SHA-256.
        let status = unsafe { BCryptFinishHash(self.0, digest.as_mut_ptr(), 32, 0) };
        (status == 0).then_some(digest)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        // SAFETY: created by BCryptCreateHash and destroyed once.
        unsafe { BCryptDestroyHash(self.0) };
    }
}

/// Hash of the whole file, or of its first and last block when `sample` is true.
pub fn hash(path: &Path, sample: bool, cancel: &AtomicBool) -> Option<Digest> {
    let mut file = fs::File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let mut hasher = Sha256::new()?;
    let mut buffer = vec![0u8; SAMPLE as usize];
    if sample && length > 2 * SAMPLE {
        for position in [0, length - SAMPLE] {
            file.seek(SeekFrom::Start(position)).ok()?;
            file.read_exact(&mut buffer).ok()?;
            if !hasher.update(&buffer) {
                return None;
            }
        }
    } else {
        loop {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let read = file.read(&mut buffer).ok()?;
            if read == 0 {
                break;
            }
            if !hasher.update(&buffer[..read]) {
                return None;
            }
        }
    }
    hasher.finish()
}

/// Two names of one file on disk share this; deleting one of them frees nothing.
fn identity(path: &Path) -> Option<(u32, u64)> {
    let file = fs::File::open(path).ok()?;
    // SAFETY: plain data structure filled by the call.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle stays open for the duration of the call.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    (ok != 0).then(|| {
        (
            info.dwVolumeSerialNumber,
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        )
    })
}

#[derive(Debug, Clone)]
pub struct Group {
    pub size: u64,
    pub digest: Digest,
    pub files: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupView {
    pub size: u64,
    pub files: Vec<Entry>,
}

/// Splits each set of candidates by a key, keeping only sets that still have two or more.
fn split(
    sets: Vec<Vec<(u32, std::path::PathBuf)>>,
    key: impl Fn(&Path) -> Option<Digest> + Sync,
) -> Vec<(Digest, Vec<(u32, std::path::PathBuf)>)> {
    sets.into_par_iter()
        .flat_map_iter(|set| {
            let mut groups: HashMap<Digest, Vec<_>> = HashMap::new();
            for (id, path) in set {
                if let Some(digest) = key(&path) {
                    groups.entry(digest).or_default().push((id, path));
                }
            }
            groups.into_iter().filter(|(_, g)| g.len() > 1)
        })
        .collect()
}

/// Groups of the user's files with identical content, the ones wasting most space first.
pub fn find(
    analysis: &Analysis,
    min_size: u64,
    cancel: &AtomicBool,
    checked: &AtomicU64,
) -> Vec<Group> {
    let mut by_size: HashMap<u64, Vec<u32>> = HashMap::new();
    for (id, file) in analysis.files.iter().enumerate() {
        if file.size >= min_size.max(1) && !file.online_only() {
            by_size.entry(file.size).or_default().push(id as u32);
        }
    }
    let candidates: Vec<Vec<(u32, std::path::PathBuf)>> = by_size
        .into_values()
        .filter(|ids| ids.len() > 1)
        .map(|ids| {
            let mut seen = HashSet::new();
            ids.into_iter()
                .filter_map(|id| {
                    let entry = analysis.file_entry(id).filter(|e| e.removable)?;
                    let path = std::path::PathBuf::from(entry.path);
                    seen.insert(identity(&path)?).then_some((id, path))
                })
                .collect::<Vec<_>>()
        })
        .filter(|set| set.len() > 1)
        .collect();

    // A cheap look at both ends first, then the whole content of the ones that still match.
    let sampled = split(candidates, |path| hash(path, true, cancel));
    let full = split(sampled.into_iter().map(|(_, set)| set).collect(), |path| {
        checked.fetch_add(1, Ordering::Relaxed);
        hash(path, false, cancel)
    });

    let mut groups: Vec<Group> = full
        .into_iter()
        .map(|(digest, set)| {
            let mut files: Vec<u32> = set.into_iter().map(|(id, _)| id).collect();
            files.sort_unstable();
            Group {
                size: analysis.files[files[0] as usize].size,
                digest,
                files,
            }
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse((g.size * (g.files.len() as u64 - 1), g.files[0])));
    groups
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct Removed {
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
}

/// Still the file that was analyzed.
fn unchanged(path: &Path, size: u64, modified: u64) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.is_file() && m.len() == size && m.last_write_time().max(m.creation_time()) == modified
    })
}

/// Sends chosen files to the Recycle Bin. From a duplicate group at least one copy, verified to
/// still have the same content, is always left in place. `send` does the actual removal.
pub fn remove_files(
    analysis: &Analysis,
    groups: &[Group],
    chosen: &HashSet<u32>,
    send: &dyn Fn(&Path) -> bool,
) -> Removed {
    let never = AtomicBool::new(false);
    let mut report = Removed::default();
    let mut ids: Vec<u32> = chosen.iter().copied().collect();
    ids.sort_unstable();
    for id in ids {
        let removed = (|| {
            let entry = analysis.file_entry(id).filter(|e| e.removable)?;
            let file = &analysis.files[id as usize];
            let path = std::path::PathBuf::from(&entry.path);
            if !unchanged(&path, file.size, file.modified) {
                return None;
            }
            if let Some(group) = groups.iter().find(|g| g.files.contains(&id)) {
                if hash(&path, false, &never)? != group.digest {
                    return None;
                }
                group
                    .files
                    .iter()
                    .filter(|other| !chosen.contains(other))
                    .filter_map(|&other| analysis.file_path(other))
                    .find(|other| hash(other, false, &never) == Some(group.digest))?;
            }
            send(&path).then_some(file.size)
        })();
        match removed {
            Some(size) => {
                report.files += 1;
                report.bytes += size;
            }
            None => report.skipped += 1,
        }
    }
    report
}

/// Sends folders that are still completely empty to the Recycle Bin.
pub fn remove_empty_folders(
    analysis: &Analysis,
    chosen: &HashSet<u32>,
    send: &dyn Fn(&Path) -> bool,
) -> Removed {
    let mut report = Removed::default();
    for &id in chosen {
        let done = analysis
            .folder_entry(id)
            .filter(|e| e.removable)
            .is_some_and(|entry| {
                let path = Path::new(&entry.path);
                fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.is_symlink())
                    && fs::read_dir(path).is_ok_and(|mut d| d.next().is_none())
                    && send(path)
            });
        if done {
            report.files += 1;
        } else {
            report.skipped += 1;
        }
    }
    report
}

/// The real removal used by the application.
pub fn to_recycle_bin(path: &Path) -> bool {
    recycle::send(path)
}
