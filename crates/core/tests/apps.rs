//! These tests only read this computer; the one that writes uses a temporary folder.
use std::fs;
use std::path::{Path, PathBuf};

use nitido_core::apps::{self, Origin};
use nitido_core::autostart::{self, executable_of};
use nitido_core::bloat::{self, Level};
use nitido_core::elevate::{self, Request};
use nitido_core::residue::{self, Uninstalled};

#[test]
fn command_lines_give_the_program_and_its_arguments() {
    let program = |c: &str| executable_of(c).unwrap().display().to_string();
    assert_eq!(program(r#""C:\A B\x.exe" /s"#), r"C:\A B\x.exe");
    assert_eq!(program(r"C:\A B\x.exe -quiet"), r"C:\A B\x.exe");
    assert!(!program(r"%SystemRoot%\notepad.exe").contains('%'));

    let system = Path::new(r"C:\Windows\System32");
    let code = "{01234567-89AB-CDEF-0123-456789ABCDEF}";
    let (msi, args) = apps::uninstall_command(code, true, "MsiExec.exe /I{junk}", system).unwrap();
    assert_eq!(
        (msi, args),
        (system.join("msiexec.exe"), format!("/x {code}"))
    );
    let (exe, args) =
        apps::uninstall_command("x", false, r#""C:\App\un.exe" /remove "a b""#, system).unwrap();
    assert_eq!(exe, PathBuf::from(r"C:\App\un.exe"));
    assert_eq!(args, r#"/remove "a b""#);
    assert!(apps::uninstall_command("x", false, "relative.exe /q", system).is_none());
}

#[test]
fn the_catalog_parses_and_never_lists_essential_software() {
    let catalog = bloat::built_in();
    for essential in [
        "Microsoft.WindowsStore",
        "Microsoft.SecHealthUI",
        "Microsoft.DesktopAppInstaller",
        "Microsoft.VCLibs",
    ] {
        assert!(catalog.advise(true, essential, essential).is_none());
    }
    let news = catalog
        .advise(true, "Microsoft.BingNews", "Noticias")
        .unwrap();
    assert_eq!(news.level, Some(Level::Conservative));
    // A keep entry wins over everything and has no level.
    let keep = catalog.advise(false, "", "NVIDIA PhysX").unwrap();
    assert_eq!(keep.level, None);
    assert!(catalog.advise(false, "", "Unknown Program").is_none());
}

#[test]
fn leftovers_are_only_exact_names_nobody_else_uses() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().to_path_buf();
    for folder in ["Coolapp", "Coolapp Pro", "Acme/Coolapp", "Acme/Other"] {
        fs::create_dir_all(base.join(folder)).unwrap();
    }
    let others = vec![base.join("Acme").join("Coolapp")];
    let app = Uninstalled {
        name: "Coolapp",
        publisher: "Acme",
        location: Some(base.to_str().unwrap()),
        others: &others,
    };
    // Not the base itself, not a similar name, not the folder another application uses.
    assert_eq!(
        residue::folders(&app, std::slice::from_ref(&base)),
        [base.join("Coolapp")]
    );
    let generic = Uninstalled {
        name: "Microsoft",
        publisher: "",
        location: None,
        others: &[],
    };
    assert!(residue::folders(&generic, std::slice::from_ref(&base)).is_empty());
}

#[test]
fn an_elevated_request_is_a_closed_format() {
    let request = Request::SetStartup {
        id: r#"Task|\a "b" & c"#.into(),
        enabled: false,
    };
    assert_eq!(elevate::decode(&elevate::encode(&request)), Some(request));
    for bad in ["", "zz", "7b7d", "not hex at all"] {
        assert_eq!(elevate::decode(bad), None, "{bad}");
    }
    assert_eq!(elevate::perform("00"), 2);
}

/// Lists what is here and checks the protections on it.
#[test]
#[cfg_attr(ci, ignore = "describes a desktop computer")]
fn what_this_computer_has() {
    let entries = autostart::list();
    println!("startup {}", entries.len());
    for e in &entries {
        println!(
            "{:?} | {} | {:?} | on={} protected={} missing={} | {:?}",
            e.source, e.name, e.class, e.enabled, e.protected, e.missing, e.publisher
        );
        assert!(!(e.protected && e.toggleable), "{}", e.name);
    }
    let all = apps::list();
    let store = all.iter().filter(|a| a.origin == Origin::Store).count();
    println!("apps {} (store {store})", all.len());
    for a in &all {
        assert!(!(a.protected && a.removable), "{}", a.name);
        if a.advice.is_some() || a.broken {
            println!(
                "{} | {:?} | protected={} broken={}",
                a.name,
                a.advice.as_ref().map(|x| x.level),
                a.protected,
                a.broken
            );
        }
    }
    assert!(store > 0, "Store packages are listed");
}
