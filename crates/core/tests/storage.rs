use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::FileTimesExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::{Duration, SystemTime};

use nitido_core::duplicates::{self, remove_empty_folders, remove_files};
use nitido_core::storage::{self, Analysis, Category, Progress};
use nitido_core::{recycle, safety};

fn write(path: &Path, size: usize, byte: u8) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![byte; size]).unwrap();
}

fn analyze(root: &Path, excluded: &[std::path::PathBuf]) -> Analysis {
    let mut analysis = storage::analyze(
        root,
        excluded,
        &AtomicBool::new(false),
        &Progress::default(),
    )
    .unwrap();
    // Temporary folders live under AppData, which the real protection list covers.
    analysis.protected.clear();
    analysis
}

fn id(analysis: &Analysis, name: &str) -> u32 {
    analysis.files.iter().position(|f| f.name == name).unwrap() as u32
}

fn groups(analysis: &Analysis) -> Vec<duplicates::Group> {
    duplicates::find(analysis, 1, &AtomicBool::new(false), &AtomicU64::new(0))
}

#[test]
fn sizes_add_up_and_links_and_exclusions_are_not_followed() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    write(&root.join("a.mp4"), 1000, 1);
    write(&root.join("one/two/b.zip"), 500, 2);
    write(&root.join("skipped/c.bin"), 9000, 3);
    write(&temp.path().join("outside/d.bin"), 7000, 4);
    let junction = root.join("link");
    assert!(Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&junction)
        .arg(temp.path().join("outside"))
        .output()
        .unwrap()
        .status
        .success());

    let analysis = analyze(&root, &[root.join("skipped")]);
    assert_eq!(analysis.folders[0].size, 1500);
    assert_eq!(analysis.folders[0].files, 2);
    let (folders, files) = analysis.contents(0, 10).unwrap();
    assert_eq!(
        folders.iter().map(|f| &f.name[..]).collect::<Vec<_>>(),
        ["one"]
    );
    assert_eq!(files[0].name, "a.mp4");
    assert_eq!(
        analysis.largest(Some(Category::Archive), 5)[0].name,
        "b.zip"
    );
    let two = analysis.find(&root.join("one").join("two")).unwrap();
    assert_eq!(
        analysis.folder_path(two).unwrap(),
        root.join("one").join("two")
    );
    fs::remove_dir(junction).unwrap();
}

#[test]
fn duplicates_need_identical_content_and_one_copy_always_stays() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    // Same size and same ends, different middle: only the full hash tells them apart.
    let mut body = vec![7u8; 400_000];
    fs::write(root.join("a.dat"), &body).unwrap();
    fs::write(root.join("copy.dat"), &body).unwrap();
    body[200_000] = 8;
    fs::write(root.join("other.dat"), &body).unwrap();
    // A second name for the same file is not a duplicate.
    fs::hard_link(root.join("a.dat"), root.join("hard.dat")).unwrap();

    let analysis = analyze(root, &[]);
    let found = groups(&analysis);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].files.len(), 2);
    assert!(!found[0].files.contains(&id(&analysis, "other.dat")));

    let removed = std::cell::RefCell::new(Vec::new());
    let send = |p: &Path| {
        removed.borrow_mut().push(p.to_path_buf());
        true
    };
    // Choosing every copy removes none of them.
    let all: HashSet<u32> = found[0].files.iter().copied().collect();
    assert_eq!(remove_files(&analysis, &found, &all, &send).files, 0);
    let one: HashSet<u32> = [found[0].files[1]].into();
    assert_eq!(remove_files(&analysis, &found, &one, &send).files, 1);
    assert_eq!(removed.borrow().len(), 1);

    // If the copy that would stay has changed since the analysis, nothing is removed.
    let kept = analysis.file_path(found[0].files[0]).unwrap();
    let mut changed = fs::read(&kept).unwrap();
    changed[1] ^= 1;
    let time = fs::metadata(&kept).unwrap().modified().unwrap();
    fs::write(&kept, changed).unwrap();
    fs::File::options()
        .write(true)
        .open(&kept)
        .unwrap()
        .set_modified(time)
        .unwrap();
    assert_eq!(remove_files(&analysis, &found, &one, &send).files, 0);
}

#[test]
fn files_of_programs_and_protected_folders_are_not_offered() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for folder in [
        "steamapps/common/game",
        "proj/node_modules",
        "proj/.git",
        "system",
        "mine",
    ] {
        write(&root.join(folder).join("big.dat"), 2000, 1);
    }
    write(&root.join("mine/library.dll"), 2000, 1);
    let mut analysis = analyze(root, &[]);
    analysis.protected = vec![root.join("system")];

    let found = groups(&analysis);
    assert!(found.is_empty(), "only one removable copy exists");
    let offered: Vec<String> = analysis
        .largest(None, 20)
        .into_iter()
        .filter(|e| e.removable)
        .map(|e| e.path)
        .collect();
    assert_eq!(
        offered,
        [root.join("mine").join("big.dat").display().to_string()]
    );
    let all: HashSet<u32> = (0..analysis.files.len() as u32).collect();
    let report = remove_files(&analysis, &found, &all, &|_| true);
    assert_eq!((report.files, report.skipped), (1, 5));
}

#[test]
fn a_folder_that_is_no_longer_empty_stays() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("empty")).unwrap();
    fs::create_dir_all(root.join("filled-later")).unwrap();
    write(&root.join("zero.txt"), 0, 0);
    let analysis = analyze(root, &[]);
    assert_eq!(analysis.empty_folders(10).len(), 2);
    assert_eq!(analysis.empty_files(10)[0].name, "zero.txt");

    write(&root.join("filled-later/new.txt"), 1, 1);
    let ids: HashSet<u32> = analysis.folders[0].folders.iter().copied().collect();
    let report = remove_empty_folders(&analysis, &ids, &|_| true);
    assert_eq!((report.files, report.skipped), (1, 1));
}

#[test]
fn old_files_and_dependency_folders_are_reported() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write(&root.join("app/package.json"), 10, 1);
    write(&root.join("app/node_modules/x/node_modules/y.js"), 5000, 1);
    write(&root.join("target/no-manifest.bin"), 5000, 1);
    write(&root.join("old.bin"), 100, 1);
    // A lone environment has no project files to date it; one inside a tool folder is not listed.
    write(&root.join("lone/.venv/pyvenv.cfg"), 3000, 1);
    write(&root.join(".tool/pkg/package.json"), 10, 1);
    write(&root.join(".tool/pkg/node_modules/z.js"), 9000, 1);
    let long_ago = SystemTime::now() - Duration::from_secs(400 * 86_400);
    let file = fs::File::options()
        .write(true)
        .open(root.join("old.bin"))
        .unwrap();
    file.set_times(
        fs::FileTimes::new()
            .set_modified(long_ago)
            .set_created(long_ago),
    )
    .unwrap();
    drop(file);

    let analysis = analyze(root, &[]);
    let old = analysis.old(365, 1, 10);
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].name, "old.bin");
    let found = analysis.dependencies(1, 10);
    let summary: Vec<_> = found
        .iter()
        .map(|d| (d.kind, d.folder.size, d.idle_days))
        .collect();
    assert_eq!(summary, [("node", 5000, Some(0)), ("python", 3000, None)]);
    let csv = analysis.to_csv(10);
    assert_eq!(csv, "path,bytes,modified\r\n");
}

#[test]
fn csv_cannot_start_a_formula() {
    assert_eq!(storage::csv_field("=cmd|x\"y"), "\"'=cmd|x\"\"y\"");
    assert_eq!(storage::date(0), "1970-01-01");
    assert_eq!(storage::date(1_798_113_600), "2026-12-24");
}

#[test]
fn a_file_really_goes_to_the_recycle_bin() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("nitido-test-file.txt");
    write(&file, 16, 1);
    assert!(safety::is_within(temp.path(), &file));
    assert!(recycle::send(&file));
    assert!(!file.exists());
    assert!(!recycle::send(Path::new("relative.txt")));
}
