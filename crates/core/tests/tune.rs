//! Nothing here writes to the registry, services or power plans: applying and restoring run against
//! a store in memory, and the rest only reads this computer.
use std::cell::RefCell;
use std::collections::HashMap;
use std::io;

use nitido_core::privacy::{self, Data, Hive, Store, Value};
use nitido_core::tune::Change;
use nitido_core::{power, profiles, services};

#[derive(Default)]
struct Memory(RefCell<HashMap<String, Data>>);

fn path(value: &Value) -> String {
    format!("{:?}/{}/{}", value.hive, value.key, value.name)
}

impl Store for Memory {
    fn read(&self, value: &Value) -> io::Result<Option<Data>> {
        Ok(self.0.borrow().get(&path(value)).cloned())
    }

    fn write(&self, value: &Value, data: Option<&Data>) -> io::Result<()> {
        match data {
            Some(data) => self.0.borrow_mut().insert(path(value), data.clone()),
            None => self.0.borrow_mut().remove(&path(value)),
        };
        Ok(())
    }
}

#[test]
fn every_setting_can_be_applied_and_put_back_exactly() {
    for setting in privacy::settings() {
        let store = Memory::default();
        // Half of the values existed before, with something else in them.
        let first = &setting.values[0];
        let old = match first.private {
            Data::Number(_) => Data::Number(77),
            Data::Text(_) => Data::Text("Allow".into()),
        };
        store.write(first, Some(&old)).unwrap();
        let before = setting.current(&store).unwrap();

        setting.apply(&store, true).unwrap();
        assert!(setting.is_private(&store).unwrap(), "{}", setting.id);
        setting.apply(&store, false).unwrap();
        assert!(setting.is_default(&store).unwrap(), "{}", setting.id);
        setting.restore(&store, &before).unwrap();
        assert_eq!(setting.current(&store).unwrap(), before, "{}", setting.id);

        assert!(setting.restore(&store, &[]).is_err());
    }
}

/// Rules may not reach security software, updates, the firewall or UAC, and nothing outside the
/// places where these settings live.
#[test]
fn rules_stay_away_from_protections() {
    let settings = privacy::settings();
    let mut ids: Vec<_> = settings.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), settings.len(), "duplicate id");
    // One UAC prompt may belong to another account, so a setting never mixes both hives.
    for setting in &settings {
        let first = setting.values[0].hive;
        assert!(
            setting.values.iter().all(|v| v.hive == first),
            "{}",
            setting.id
        );
    }
    for value in settings.iter().flat_map(|s| &s.values) {
        let key = value.key.to_lowercase();
        for forbidden in [
            "defender",
            "windowsupdate",
            "firewall",
            r"policies\system",
            "services",
            r"currentversion\run",
            "smartscreen",
        ] {
            assert!(!key.contains(forbidden), "{key}");
        }
        assert!(key.starts_with(r"software\"), "{key}");
        // An elevated process may only write machine policies.
        if value.hive == Hive::Machine {
            assert!(key.starts_with(r"software\policies\microsoft\"), "{key}");
        }
    }
}

#[test]
fn profiles_and_service_rules_refer_to_things_that_exist() {
    for profile in profiles::built_in() {
        profiles::check(&profile).unwrap();
        for change in &profile.changes {
            if let Change::Service { name, .. } = change {
                assert!(services::rules().iter().any(|r| &r.name == name), "{name}");
            }
        }
    }
    let mut bad = profiles::built_in().remove(0);
    bad.changes = vec![Change::Privacy {
        id: "nope".into(),
        private: true,
    }];
    assert!(profiles::check(&bad).is_err());
    assert!(serde_json::from_str::<Change>(r#"{"run":{"command":"calc"}}"#).is_err());
}

#[test]
#[cfg_attr(ci, ignore = "describes a desktop computer")]
fn what_this_computer_reports() {
    let (build, edition) = privacy::windows_version();
    println!("build {build} {edition}");
    for setting in privacy::settings() {
        println!(
            "{} compatible={} private={:?}",
            setting.id,
            setting.compatible(build),
            setting
                .is_private(&privacy::Registry)
                .map_err(|e| e.to_string())
        );
    }
    let all = services::catalog();
    println!("services {}", all.len());
    for s in all.iter().filter(|s| s.third_party || s.rule.is_some()) {
        println!(
            "{} start={} changeable={} protected={} missing={} deps={}",
            s.name,
            s.start,
            s.changeable,
            s.protected,
            s.missing,
            s.depends.len()
        );
    }
    for s in &all {
        assert!(!(s.protected && s.changeable), "{}", s.name);
        assert!(
            s.third_party || s.rule.is_some() || !s.changeable,
            "{}",
            s.name
        );
    }
    for s in all
        .iter()
        .filter(|s| ["WinDefend", "wuauserv", "mpssvc"].contains(&s.name.as_str()))
    {
        assert!(!s.changeable, "{}", s.name);
    }
    let schemes = power::schemes();
    println!("power {:?}", schemes);
    assert!(schemes.iter().any(|s| s.active));
}
