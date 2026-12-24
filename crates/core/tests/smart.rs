use nitido_core::smart::{attributes, from_attributes, from_nvme_log, verdict};

fn block(entries: &[(u8, u8, u64)]) -> Vec<u8> {
    let mut data = vec![0u8; 512];
    for (i, &(id, value, raw)) in entries.iter().enumerate() {
        let at = 2 + i * 12;
        data[at] = id;
        data[at + 3] = value;
        data[at + 4] = value;
        data[at + 5..at + 11].copy_from_slice(&raw.to_le_bytes()[..6]);
    }
    data
}

#[test]
fn pending_sectors_put_a_disk_at_risk() {
    let data = block(&[(9, 43, 41_705), (194, 127, 20), (197, 200, 95)]);
    let health = from_attributes(attributes(&data), true, false);
    assert_eq!(health.temperature, Some(20));
    assert_eq!(health.hours, Some(41_705));
    assert_eq!(health.findings.len(), 1);
    assert_eq!(
        (health.findings[0].code, health.findings[0].count),
        ("pending", 95)
    );
    assert_eq!(verdict(&health, true), "risk");
}

#[test]
fn packed_values_and_solid_state_drives_are_not_misread() {
    // The high bytes of a temperature carry its history, and 199 is vendor data on many SSDs.
    let data = block(&[
        (194, 250, 0x0036_0009_0018),
        (199, 100, 524_344),
        (231, 95, 95),
    ]);
    let health = from_attributes(attributes(&data), false, false);
    assert_eq!(health.temperature, Some(24));
    assert_eq!(health.life_left, Some(95));
    assert!(health.findings.is_empty());
    assert_eq!(verdict(&health, true), "good");
    assert_eq!(verdict(&Default::default(), false), "unknown");
}

#[test]
fn worn_parking_and_reallocations_are_only_to_watch() {
    let data = block(&[(5, 100, 8), (193, 1, 4_089_219)]);
    let health = from_attributes(attributes(&data), true, false);
    assert_eq!(verdict(&health, true), "watch");
    assert_eq!(health.findings[1].count, 4_089_219);
}

#[test]
fn nvme_log_is_decoded() {
    let mut log = vec![0u8; 512];
    log[1..3].copy_from_slice(&307u16.to_le_bytes());
    log[3] = 100;
    log[4] = 10;
    log[5] = 7;
    log[128..136].copy_from_slice(&1234u64.to_le_bytes());
    let health = from_nvme_log(&log).unwrap();
    assert_eq!(
        (health.temperature, health.life_left, health.hours),
        (Some(34), Some(93), Some(1234))
    );
    assert_eq!(verdict(&health, true), "good");
    log[0] = 1;
    assert_eq!(verdict(&from_nvme_log(&log).unwrap(), true), "risk");
}

/// Read-only: prints what the drives of this computer report.
#[test]
#[ignore = "depends on the hardware"]
fn real_disks_answer() {
    for disk in nitido_core::smart::disks() {
        println!(
            "DISK {} {:?} {} {} {} temp={:?} hours={:?} life={:?} {:?}",
            disk.name,
            disk.letters,
            disk.bus,
            disk.media,
            disk.verdict,
            disk.health.temperature,
            disk.health.hours,
            disk.health.life_left,
            disk.health.findings
        );
    }
}
