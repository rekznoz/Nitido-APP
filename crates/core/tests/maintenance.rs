//! Read-only: nothing is repaired, flushed or created. The network check is ignored by default
//! because it contacts other machines.
use nitido_core::diagnose::{self, Volume};
use nitido_core::elevate::{self, Request};
use nitido_core::events;
use nitido_core::repair::Repair;

#[test]
fn only_fixed_tools_on_known_volumes() {
    let volumes = [
        Volume {
            drive: "C:".into(),
            file_system: "NTFS".into(),
        },
        Volume {
            drive: "E:".into(),
            file_system: "exFAT".into(),
        },
    ];
    let optimize = |drive: &str| Repair::Optimize {
        drive: drive.into(),
    };
    assert_eq!(
        optimize("C:").command(&volumes).unwrap().unwrap().1[..2],
        ["C:".to_string(), "/O".to_string()]
    );
    for bad in ["Z:", "C: /X", r"C:\", "", "c:"] {
        assert!(optimize(bad).command(&volumes).is_err(), "{bad}");
    }
    let check = Repair::CheckDisk { drive: "E:".into() };
    assert!(check.command(&volumes).is_err(), "needs NTFS");
    // There are no restore points on Windows Server, so the request is refused there.
    let restore = Repair::RestorePoint.command(&volumes);
    if nitido_core::system::is_server() {
        assert!(restore.is_err());
    } else {
        assert!(restore.unwrap().is_none());
    }

    let request = Request::Repair(optimize("C:"));
    assert_eq!(elevate::decode(&elevate::encode(&request)), Some(request));
}

#[test]
fn small_parsers() {
    let xml =
        "<Event><System><Provider Name='Disk' Guid='x'/><EventID Qualifiers='49156'>7</EventID>\
               <Level>2</Level><TimeCreated SystemTime='2026-01-02T03:04:05Z'/></System></Event>";
    assert_eq!(events::attribute(xml, "Provider Name"), Some("Disk"));
    assert_eq!(events::element(xml, "EventID"), Some("7"));
    assert_eq!(events::element(xml, "Level"), Some("2"));
    assert_eq!(
        diagnose::cim_date("20060621000000.******+***"),
        "2006-06-21"
    );
    assert_eq!(diagnose::cim_date(""), "");
    let report = "<Battery><DesignCapacity>50000</DesignCapacity>\
                  <FullChargeCapacity>41000</FullChargeCapacity><CycleCount>0</CycleCount></Battery>";
    let battery = diagnose::parse_battery(report).unwrap();
    assert_eq!(
        (battery.design, battery.full, battery.cycles),
        (50000, 41000, None)
    );
    assert!(diagnose::parse_battery("<x/>").is_none());
}

#[test]
#[cfg_attr(ci, ignore = "describes a desktop computer")]
fn what_this_computer_reports() {
    println!("pending {:?}", diagnose::pending_reboot());
    let volumes = diagnose::volumes();
    println!("volumes {volumes:?}");
    assert!(volumes.iter().any(|v| v.drive == "C:"));
    let drivers = diagnose::drivers().unwrap();
    println!("drivers {}", drivers.len());
    for d in drivers.iter().filter(|d| d.problem != 0 || !d.signed) {
        println!("  {} problem={} signed={}", d.device, d.problem, d.signed);
    }
    println!("first {:?}", drivers.iter().find(|d| !d.date.is_empty()));
    let errors = events::errors();
    println!("errors {}", errors.len());
    for e in errors.iter().take(5) {
        println!(
            "  {} {} x{} msg={}",
            e.provider,
            e.event,
            e.count,
            e.message.len()
        );
    }
    let updates = events::updates();
    println!(
        "updates {} failed {}",
        updates.len(),
        updates.iter().filter(|u| !u.ok).count()
    );
    println!("battery {}", diagnose::has_battery());
}

#[test]
#[ignore = "contacts the gateway and Microsoft's test host"]
fn network_check() {
    let network = diagnose::network().unwrap();
    println!("{network:#?}");
}
