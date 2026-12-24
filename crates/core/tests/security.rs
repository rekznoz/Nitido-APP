//! What the elevated copy refuses, since anyone who can run the program can ask it. Nothing here
//! changes the computer.
use nitido_core::autostart::restore_allowed;
use nitido_core::elevate::{self, Request};
use nitido_core::startup::{Entry, Source};
use nitido_core::{keymap, services, storage};

fn entry(source: Source) -> Entry {
    Entry::new(source, "x", "x".into(), "x".into(), true)
}

#[test]
fn a_forged_restore_cannot_reach_protected_entries_or_odd_values() {
    let manual = 3u32.to_le_bytes();
    assert!(restore_allowed(&entry(Source::Service), Some(&manual)).is_ok());
    let disabled = 4u32.to_le_bytes();
    assert!(restore_allowed(&entry(Source::Service), Some(&disabled)).is_err());
    assert!(restore_allowed(&entry(Source::Service), None).is_err());
    assert!(restore_allowed(&entry(Source::Task), Some(&[7])).is_err());
    assert!(restore_allowed(&entry(Source::MachineRun), Some(&[3; 13])).is_err());
    for source in [Source::Service, Source::Task, Source::MachineRun] {
        let mut protected = entry(source);
        protected.protected = true;
        protected.toggleable = false;
        assert!(
            restore_allowed(&protected, Some(&manual)).is_err(),
            "{source:?}"
        );
    }
}

#[test]
fn windows_services_are_recognised_without_the_environment() {
    std::env::set_var("SystemRoot", r"Z:\elsewhere");
    let windows = r"C:\Windows\system32\svchost.exe -k netsvcs";
    assert!(!services::third_party(windows));
    assert!(!services::third_party(&format!(r"\??\{windows}")));
    assert!(services::third_party(
        r#""C:\Program Files\App\service.exe""#
    ));
    for name in ["WinDefend", "wuauserv", "mpssvc", "BITS"] {
        assert!(services::never_changed(name), "{name}");
    }
    assert!(services::rules()
        .iter()
        .all(|r| !services::never_changed(&r.name)));
}

#[test]
fn key_maps_that_would_lock_the_user_out_are_never_written() {
    let no_delete = keymap::encode(&[(0xE053, 0)]);
    let request = Request::RestoreKeymap(Some(no_delete.clone()));
    assert!(elevate::decode(&elevate::encode(&request)).is_some());
    // Refused before the registry is opened.
    let error = keymap::write(Some(&no_delete)).unwrap_err();
    assert!(error.to_string().contains("unsafe"), "{error}");
    assert!(keymap::write(Some(&[1, 2, 3])).is_err());
}

#[test]
fn exported_text_cannot_become_a_spreadsheet_formula() {
    for text in ["=1+1", "+x", "-x", "@x"] {
        assert!(storage::csv_field(text).starts_with("\"'"), "{text}");
    }
}
