use nitido_core::rules::Text;
use nitido_core::snapshot::{capture, compare, Item, Kind};

fn item(kind: Kind, id: &str, state: &str) -> Item {
    Item {
        kind,
        id: id.into(),
        name: Text {
            es: id.into(),
            en: id.into(),
        },
        state: state.into(),
    }
}

#[test]
fn reports_what_appeared_vanished_or_changed() {
    let before = [
        item(Kind::Startup, "kept", "on"),
        item(Kind::Startup, "gone", "on"),
        item(Kind::Service, "svc", "3"),
    ];
    let after = [
        item(Kind::Startup, "kept", "on"),
        item(Kind::Startup, "new", "off"),
        item(Kind::Service, "svc", "2"),
    ];
    let found = compare(&before, &after);
    let summary: Vec<_> = found
        .iter()
        .map(|d| {
            (
                d.name.es.as_str(),
                d.before.as_ref().map(|t| t.es.as_str()),
                d.after.as_ref().map(|t| t.es.as_str()),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("gone", Some("Se inicia"), None),
            ("new", None, Some("No se inicia")),
            ("svc", Some("Inicio manual"), Some("Inicio automático")),
        ]
    );
}

#[test]
fn a_kind_that_could_not_be_read_is_not_reported_as_removed() {
    let before = [item(Kind::Service, "svc", "2")];
    assert!(compare(&before, &[item(Kind::Startup, "a", "on")]).is_empty());
}

/// Read-only: the same computer compared with itself a moment later.
#[test]
#[cfg_attr(ci, ignore = "describes a desktop computer")]
fn this_computer_has_not_changed_within_a_moment() {
    let first = capture();
    println!("SNAPSHOT {} items", first.len());
    for kind in [Kind::Startup, Kind::Service, Kind::Setting] {
        assert!(first.iter().any(|i| i.kind == kind), "{kind:?}");
    }
    let found = compare(&first, &capture());
    assert!(found.is_empty(), "{found:?}");
}
