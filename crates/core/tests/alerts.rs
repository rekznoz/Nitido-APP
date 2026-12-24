use nitido_core::alerts::{self, Notice, Volume};
use nitido_core::settings::Language;
use nitido_core::smart::{DiskHealth, Finding, Health};

const GB: u64 = 1024 * 1024 * 1024;

fn volume(free: u64) -> Volume {
    Volume {
        mount: "C:".into(),
        total: 100 * GB,
        free,
    }
}

fn disk(verdict: &'static str, pending: u64) -> DiskHealth {
    DiskHealth {
        name: "Disk".into(),
        bus: "sata",
        media: "hdd",
        bytes: 0,
        letters: vec!["F:".into()],
        verdict,
        health: Health {
            findings: vec![Finding {
                code: "pending",
                count: pending,
                serious: true,
            }],
            ..Health::default()
        },
    }
}

#[test]
fn tells_only_full_drives_and_damaged_disks() {
    assert!(alerts::current(&[volume(11 * GB)], &[disk("watch", 1)], Language::Es).is_empty());
    let found = alerts::current(&[volume(10 * GB)], &[disk("risk", 95)], Language::Es);
    assert_eq!(found.len(), 2);
    assert!(found[1].title.contains("F:"));
}

#[test]
fn each_situation_is_told_once_and_again_if_it_worsens_or_returns() {
    let now = |pending| alerts::current(&[], &[disk("risk", pending)], Language::En);
    let (new, told) = alerts::fresh(now(95), &Default::default());
    assert_eq!(new.len(), 1);
    assert!(alerts::fresh(now(95), &told).0.is_empty());
    assert_eq!(alerts::fresh(now(96), &told).0.len(), 1);
    let (_, told) = alerts::fresh(Vec::new(), &told);
    assert_eq!(alerts::fresh(now(95), &told).0.len(), 1);
}

/// Shows one real notification and checks Windows accepted it, then removes the registration.
#[test]
#[ignore = "shows a notification on this computer"]
fn a_notification_reaches_windows() {
    alerts::register().unwrap();
    // Twice and from different threads, as the program does it.
    for n in 1..=2 {
        std::thread::spawn(move || {
            alerts::show(&Notice {
                key: "test".into(),
                title: format!("Nítido: aviso de prueba {n}"),
                body: "Los avisos funcionan.".into(),
            })
            .unwrap();
        })
        .join()
        .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    let held = alerts::held();
    println!("HELD {held:?}");
    alerts::unregister();
}
