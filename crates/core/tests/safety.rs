use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::FileTimesExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use nitido_core::cleanup::{clean, scan};
use nitido_core::history::{History, Operation};
use nitido_core::rules::{self, Bases, Rule};
use nitido_core::startup::Startup;
use nitido_core::{recycle, safety};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const NOT_RUNNING: fn(&str) -> bool = |_| false;

fn rule() -> Rule {
    rules::parse(
        r#"
        [[rule]]
        id = "test"
        category = "system"
        name = { es = "a", en = "a" }
        info = { es = "a", en = "a" }
        source = "test"
        min_age_hours = 24
        blocking = ["app.exe"]
        roots = [{ base = "local", path = "Temp" }]
        "#,
    )
    .expect("test rule")
    .remove(0)
}

/// Creates a file last written three days ago.
fn old_file(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().expect("parent")).expect("folders");
    fs::write(path, content).expect("write");
    let file = fs::File::options().write(true).open(path).expect("open");
    let past = SystemTime::now() - Duration::from_secs(3 * 86_400);
    file.set_times(fs::FileTimes::new().set_modified(past).set_created(past))
        .expect("set time");
}

fn temp() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().to_path_buf();
    (dir, path)
}

fn junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([link, target])
        .output()
        .expect("mklink");
    assert!(status.status.success());
}

#[test]
fn protected_folders_are_never_roots() {
    for path in [
        r"C:\",
        r"C:\Users",
        r"C:\Windows",
        r"C:\Windows\System32\config",
        r"\\server\share\temp",
        r"temp",
    ] {
        assert!(!safety::is_safe_root(Path::new(path)), "{path}");
    }
    for folder in [
        dirs::home_dir(),
        dirs::data_local_dir(),
        dirs::document_dir(),
    ]
    .into_iter()
    .flatten()
    {
        assert!(!safety::is_safe_root(&folder), "{}", folder.display());
    }
}

/// The 8.3 spelling, or the same path where the drive has short names turned off.
fn short(path: &Path) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = [0u16; 1024];
    // SAFETY: a NUL-terminated input and the length of the output buffer are passed.
    let length = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetShortPathNameW(
            wide.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    } as usize;
    assert!(length > 0 && length < buffer.len(), "short path");
    std::ffi::OsString::from_wide(&buffer[..length]).into()
}

#[test]
fn short_names_neither_block_cleaning_nor_bypass_protection() {
    let (_guard, root) = temp();
    let folder = root.join("a folder with a long name");
    old_file(&folder.join("file.tmp"), &[0; 8]);
    let folder = short(&folder);
    let cancel = AtomicBool::new(false);
    let preview = scan(
        &rule(),
        std::slice::from_ref(&folder),
        &NOT_RUNNING,
        &cancel,
    );
    let done = clean(
        &rule(),
        &preview,
        &HashSet::new(),
        false,
        &NOT_RUNNING,
        &cancel,
    );
    assert_eq!((done.deleted, done.skipped), (1, 0));

    let programs = PathBuf::from(std::env::var_os("ProgramFiles").expect("program files"));
    assert!(!safety::is_safe_root(&short(&programs)));
}

#[test]
fn containment_is_by_component() {
    let root = Path::new(r"C:\a\temp");
    assert!(safety::is_within(root, Path::new(r"C:\A\Temp\x")));
    assert!(!safety::is_within(root, Path::new(r"C:\a\temporary\x")));
    assert!(!safety::is_within(root, Path::new(r"C:\a\temp\..\x")));
}

#[test]
fn built_in_rules_only_cover_safe_folders() {
    let bases = Bases::for_this_computer().expect("bases");
    for rule in rules::built_in() {
        assert!(!rule.source.is_empty());
        for folder in rule.folders(&bases) {
            assert!(
                safety::is_safe_root(&folder),
                "{}: {}",
                rule.id,
                folder.display()
            );
        }
    }
}

#[test]
fn rules_cannot_escape_their_base() {
    for path in ["../secrets", "C:/Windows", "/etc"] {
        let text = format!(
            "[[rule]]\nid='x'\ncategory='c'\nname={{es='a',en='a'}}\ninfo={{es='a',en='a'}}\nsource='s'\nroots=[{{base='local',path='{path}'}}]"
        );
        assert!(rules::parse(&text).is_err(), "{path}");
    }
}

#[test]
fn only_previewed_and_selected_files_are_deleted() {
    let (_guard, root) = temp();
    old_file(&root.join("sub/big.tmp"), &[0; 100]);
    old_file(&root.join("keep.tmp"), &[0; 10]);
    fs::write(root.join("recent.tmp"), "new").expect("write");
    let cancel = AtomicBool::new(false);

    let preview = scan(&rule(), std::slice::from_ref(&root), &NOT_RUNNING, &cancel);
    assert_eq!(preview.bytes(), 110);
    old_file(&root.join("later.tmp"), &[0; 5]);

    // Index 1 is "keep.tmp": files are ordered by size.
    let excluded = HashSet::from([1]);
    let simulated = clean(&rule(), &preview, &excluded, true, &NOT_RUNNING, &cancel);
    assert_eq!(simulated.deleted, 1);
    assert!(
        root.join("sub/big.tmp").exists(),
        "a dry run must not delete"
    );

    let done = clean(&rule(), &preview, &excluded, false, &NOT_RUNNING, &cancel);
    assert_eq!((done.deleted, done.bytes), (1, 100));
    assert!(!root.join("sub/big.tmp").exists());
    for kept in ["keep.tmp", "recent.tmp", "later.tmp"] {
        assert!(root.join(kept).exists(), "{kept}");
    }
}

#[test]
fn a_folder_swapped_for_a_junction_is_not_followed() {
    let (_a, root) = temp();
    let (_b, outside) = temp();
    old_file(&root.join("sub/data.bin"), &[0; 10]);
    let cancel = AtomicBool::new(false);
    let preview = scan(&rule(), std::slice::from_ref(&root), &NOT_RUNNING, &cancel);

    let target = outside.join("data.bin");
    old_file(&target, &[0; 10]);
    let original = fs::metadata(root.join("sub/data.bin"))
        .and_then(|m| m.modified())
        .expect("time");
    fs::File::options()
        .write(true)
        .open(&target)
        .and_then(|f| f.set_modified(original))
        .expect("time");
    fs::remove_dir_all(root.join("sub")).expect("remove");
    junction(&root.join("sub"), &outside);

    let done = clean(
        &rule(),
        &preview,
        &HashSet::new(),
        false,
        &NOT_RUNNING,
        &cancel,
    );
    assert_eq!(done.deleted, 0);
    assert!(target.exists());
    assert!(
        scan(&rule(), std::slice::from_ref(&root), &NOT_RUNNING, &cancel)
            .files
            .is_empty()
    );
    fs::remove_dir(root.join("sub")).expect("remove junction");
}

#[test]
fn changed_files_and_running_applications_are_left_alone() {
    let (_guard, root) = temp();
    old_file(&root.join("a.tmp"), &[0; 10]);
    let cancel = AtomicBool::new(false);
    let preview = scan(&rule(), std::slice::from_ref(&root), &NOT_RUNNING, &cancel);

    assert_eq!(
        clean(
            &rule(),
            &preview,
            &HashSet::new(),
            false,
            &|_| true,
            &cancel
        )
        .deleted,
        0
    );
    assert_eq!(
        scan(&rule(), std::slice::from_ref(&root), &|_| true, &cancel)
            .blocked_by
            .as_deref(),
        Some("app.exe")
    );

    fs::write(root.join("a.tmp"), "changed after the preview").expect("write");
    let done = clean(
        &rule(),
        &preview,
        &HashSet::new(),
        false,
        &NOT_RUNNING,
        &cancel,
    );
    assert_eq!((done.deleted, done.skipped), (0, 1));
}

#[test]
fn emptying_without_a_drive_is_refused() {
    assert!(!recycle::empty(""));
    assert!(!recycle::empty(r"C:\folder"));
}

#[test]
fn startup_changes_restore_the_exact_previous_state() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let base = format!(r"Software\NitidoTests\{}", std::process::id());
    let (user, _) = hkcu.create_subkey(format!(r"{base}\user")).expect("key");
    let (machine, _) = hkcu.create_subkey(format!(r"{base}\machine")).expect("key");
    let (run, _) = user
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .expect("run");
    run.set_value("Demo", &"demo.exe").expect("value");
    run.set_value("SecurityHealth", &"security.exe")
        .expect("value");
    let startup = Startup::new(user, machine, None, None);
    let find = |name: &str| {
        startup
            .list()
            .into_iter()
            .find(|e| e.name == name)
            .expect("entry")
    };

    let (_, previous) = startup
        .set_enabled(&find("Demo").id, false)
        .expect("disable");
    assert!(!find("Demo").enabled);
    startup.restore(&previous).expect("restore");
    assert!(find("Demo").enabled);
    assert_eq!(previous.data, None);
    assert!(startup
        .set_enabled(&find("SecurityHealth").id, false)
        .is_err());

    hkcu.delete_subkey_all(&base).expect("cleanup");
}

#[test]
fn history_keeps_operations() {
    let (_guard, root) = temp();
    let history = History::open(&root.join("h.db")).expect("open");
    let id = history
        .add(&Operation {
            kind: "startup".into(),
            reversible: true,
            previous: Some("{}".into()),
            ..Default::default()
        })
        .expect("add");
    history.mark_reverted(id).expect("mark");
    let stored = history.get(id).expect("get").expect("row");
    assert!(stored.reverted && stored.previous.is_some());
}

#[test]
fn a_fresh_copy_with_an_old_write_time_is_kept() {
    let (_guard, root) = temp();
    let path = root.join("just-extracted.dll");
    fs::write(&path, "new").expect("write");
    let past = SystemTime::now() - Duration::from_secs(30 * 86_400);
    let file = fs::File::options().write(true).open(&path).expect("open");
    file.set_modified(past).expect("set time");
    drop(file);

    let preview = scan(
        &rule(),
        std::slice::from_ref(&root),
        &NOT_RUNNING,
        &AtomicBool::new(false),
    );
    assert!(preview.files.is_empty());
}

#[test]
fn a_failure_or_a_cancellation_midway_leaves_the_rest_intact() {
    let (_guard, root) = temp();
    for (name, size) in [("a.tmp", 30), ("locked.tmp", 20), ("c.tmp", 10)] {
        old_file(&root.join(name), &vec![0; size]);
    }
    let cancel = AtomicBool::new(false);
    let preview = scan(&rule(), std::slice::from_ref(&root), &NOT_RUNNING, &cancel);

    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    let cancelled = clean(
        &rule(),
        &preview,
        &HashSet::new(),
        false,
        &NOT_RUNNING,
        &cancel,
    );
    assert_eq!(cancelled.deleted, 0);
    cancel.store(false, std::sync::atomic::Ordering::SeqCst);

    // Held open by "another program" without sharing: Windows refuses to delete it.
    let held = std::os::windows::fs::OpenOptionsExt::share_mode(&mut fs::File::options(), 0)
        .read(true)
        .open(root.join("locked.tmp"))
        .expect("lock");
    let done = clean(
        &rule(),
        &preview,
        &HashSet::new(),
        false,
        &NOT_RUNNING,
        &cancel,
    );
    assert_eq!((done.deleted, done.skipped), (2, 1));
    assert!(root.join("locked.tmp").exists());
    drop(held);
}
