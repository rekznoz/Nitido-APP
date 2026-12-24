use nitido_core::privacy;
use nitido_core::system::{self, is_server_type, windows_name};

#[test]
fn names_each_windows_from_its_build_and_kind() {
    assert_eq!(windows_name(26100, true), "Windows Server 2025");
    assert_eq!(windows_name(26100, false), "Windows 11");
    assert_eq!(windows_name(20348, true), "Windows Server 2022");
    assert_eq!(windows_name(19045, false), "Windows 10");
    assert!(is_server_type("Server Core") && !is_server_type("Client"));
}

#[test]
fn desktop_only_features_are_not_offered_on_a_server() {
    let copilot = privacy::find("copilot").unwrap();
    let telemetry = privacy::find("diagnostic-data").unwrap();
    assert!(!copilot.compatible_on(26100, true));
    assert!(copilot.compatible_on(26100, false));
    assert!(telemetry.compatible_on(26100, true));
}

/// Read-only, on whatever computer runs the tests.
#[test]
fn describes_this_computer() {
    let info = system::info();
    println!(
        "SYSTEM {} {} build {}",
        info.windows, info.edition, info.build
    );
    assert_eq!(info.server, system::is_server());
    assert_eq!(info.windows.starts_with("Windows Server"), info.server);
}
