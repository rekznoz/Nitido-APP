use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use nitido_core::performance::Sampler;
use nitido_core::processes::{self, Priority, Processes, Refusal, Row};
use nitido_core::{connections, fileinfo, gpu};

/// A harmless process of our own to act on; killed if the test fails midway.
struct Victim(Child);

impl Victim {
    fn start() -> Self {
        let child = Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .expect("ping");
        Self(child)
    }
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn row(list: &mut Processes, pid: u32) -> Row {
    list.list()
        .into_iter()
        .find(|r| r.pid == pid)
        .expect("process listed")
}

#[test]
fn system_names_are_protected_only_where_windows_keeps_them() {
    assert!(processes::is_protected_name(
        "lsass.exe",
        Some(Path::new(r"C:\Windows\System32\lsass.exe"))
    ));
    assert!(processes::is_protected_name("System", None));
    assert!(!processes::is_protected_name(
        "svchost.exe",
        Some(Path::new(r"C:\Users\x\AppData\Local\Temp\svchost.exe"))
    ));
    assert!(!processes::is_protected_name("notepad.exe", None));
}

#[test]
fn a_tree_is_listed_deepest_first_and_ignores_reused_ids() {
    let processes = [
        (10, None, 100),
        (11, Some(10), 110),
        (12, Some(11), 120),
        // Older than its "parent": the id 10 was reused.
        (13, Some(10), 50),
    ];
    assert_eq!(
        processes::descendants(&processes, 10),
        vec![(12, 120), (11, 110)]
    );
}

#[test]
fn system_processes_and_ourselves_cannot_be_ended() {
    let mut list = Processes::new().expect("sampler");
    let rows = list.list();
    let own = rows
        .iter()
        .find(|r| r.pid == std::process::id())
        .expect("own row");
    assert!(own.protected);
    assert_eq!(
        processes::terminate(own.pid, own.created.parse().expect("number")),
        Err(Refusal::Protected)
    );
    assert_eq!(processes::terminate(4, 1), Err(Refusal::Protected));
    let services = rows
        .iter()
        .find(|r| r.name.eq_ignore_ascii_case("services.exe"))
        .expect("services.exe");
    assert!(services.protected);
}

#[test]
fn a_stale_identity_is_refused_and_the_real_one_works() {
    let victim = Victim::start();
    let pid = victim.0.id();
    let mut list = Processes::new().expect("sampler");
    let seen = row(&mut list, pid);
    let created: u64 = seen.created.parse().expect("number");
    assert!(!seen.protected);

    assert_eq!(processes::terminate(pid, created + 1), Err(Refusal::Gone));

    let previous =
        processes::set_tuning(pid, created, Some(Priority::BelowNormal), Some(1)).expect("tune");
    let details = list.details(pid, created).expect("details");
    assert_eq!(details.priority, Some(Priority::BelowNormal));
    assert_eq!(details.affinity.as_deref(), Some("1"));
    assert_eq!(details.signature.status, "valid");
    assert!(details.command.contains("127.0.0.1"));
    processes::set_tuning(pid, created, previous.priority, previous.affinity).expect("restore");
    let restored = list.details(pid, created).expect("details");
    assert_eq!(restored.priority, previous.priority);

    processes::terminate(pid, created).expect("end");
    std::thread::sleep(Duration::from_millis(300));
    assert!(list.list().iter().all(|r| r.pid != pid));
}

#[test]
fn ending_a_tree_ends_the_children() {
    let parent = Command::new("cmd")
        .args(["/c", "ping -n 60 127.0.0.1 >nul"])
        .spawn()
        .expect("cmd");
    let victim = Victim(parent);
    std::thread::sleep(Duration::from_millis(700));
    let mut list = Processes::new().expect("sampler");
    let root = row(&mut list, victim.0.id());

    let result =
        processes::terminate_tree(root.pid, root.created.parse().expect("number")).expect("tree");
    assert!(result.ended >= 2, "{result:?}");
    std::thread::sleep(Duration::from_millis(300));
    assert!(list.list().iter().all(|r| r.parent != Some(root.pid)));
}

#[test]
fn listening_ports_are_attributed_to_their_process() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address").to_string();
    let found = connections::list()
        .into_iter()
        .find(|c| c.local == address)
        .expect("listed");
    assert_eq!(
        (found.pid, found.protocol, found.state),
        (std::process::id(), "TCP", "LISTEN")
    );
}

#[test]
fn windows_binaries_are_recognised_as_signed() {
    let windows = std::env::var("SystemRoot").expect("SystemRoot");
    let notepad = Path::new(&windows).join(r"System32\notepad.exe");
    let signature = fileinfo::signature(&notepad);
    assert_eq!(signature.status, "valid", "{signature:?}");
    assert!(signature.signer.is_some_and(|s| s.contains("Microsoft")));
    assert!(fileinfo::version(&notepad)
        .company
        .is_some_and(|c| c.contains("Microsoft")));

    // The test program itself is not signed.
    let own = std::env::current_exe().expect("exe");
    assert_eq!(fileinfo::signature(&own).status, "unsigned");
}

#[test]
fn gpu_counter_names_are_understood() {
    let parsed = gpu::parse_instance("pid_42_luid_0x00000000_0x0000A1B2_phys_0_eng_3_engtype_3D")
        .expect("instance");
    assert_eq!(
        (parsed.pid, parsed.luid, parsed.engine.as_str()),
        (Some(42), 0xA1B2, "3D")
    );
    let value = |pid: u32, engine: u32, percent: f64| {
        (
            format!("pid_{pid}_luid_0x0_0x1_phys_0_eng_{engine}_engtype_x"),
            percent,
        )
    };
    let (adapters, processes) =
        gpu::busiest(&[value(1, 0, 20.0), value(2, 0, 30.0), value(1, 1, 10.0)]);
    assert_eq!(adapters[&1], 50.0);
    assert_eq!(processes[&1], 20.0);
}

#[test]
fn readings_are_plausible() {
    let mut sampler = Sampler::new().expect("sampler");
    sampler.read();
    std::thread::sleep(Duration::from_millis(1100));
    let reading = sampler.read();
    assert!(!reading.cpu.per_core.is_empty());
    assert!(reading.memory.commit_limit >= reading.memory.committed);
    assert!(reading.memory.committed > 0);
    assert!(!reading.disks.is_empty());
    assert!(reading
        .disks
        .iter()
        .all(|d| (0.0..=100.0).contains(&d.active)));
    // Shown with --nocapture to compare against Task Manager.
    println!("mhz={:?}", reading.cpu.mhz);
    for gpu in &reading.gpus {
        println!("{gpu:?}");
    }
    for disk in &reading.disks {
        println!("disk {} active={:.1}", disk.name, disk.active);
    }
}
