//! Nothing here writes the registry, registers shortcuts, presses keys or opens applications.
use nitido_core::elevate::{self, Request};
use nitido_core::hotkeys::{self, Action, Binding};
use nitido_core::modules::{self, Keyboard, Launcher};
use nitido_core::{keymap, launcher, privacy};

#[test]
fn shortcuts_need_a_modifier_unless_they_are_function_keys() {
    assert!(hotkeys::parse("Ctrl+Alt+Space").is_some());
    assert!(hotkeys::parse("F9").is_some());
    assert!(hotkeys::parse(&Launcher::default().hotkey).is_some());
    assert!(hotkeys::parse("win + k").is_some());
    for bad in ["K", "Shift+K", "F12", "Ctrl+", "Ctrl+K+J", "Ctrl+Foo", ""] {
        assert!(hotkeys::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn key_maps_keep_the_keys_needed_to_sign_in() {
    let caps_to_ctrl = vec![(0x3A, 0x1D)];
    keymap::check(&caps_to_ctrl).unwrap();
    let bytes = keymap::encode(&caps_to_ctrl);
    assert_eq!(
        bytes,
        [0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0x1D, 0, 0x3A, 0, 0, 0, 0, 0]
    );
    assert_eq!(keymap::decode(&bytes), Some(caps_to_ctrl));
    assert_eq!(keymap::decode(&bytes[..19]), None);
    // No Delete, no Alt, a letter, a repeated key.
    for bad in [
        vec![(0xE053, 0)],
        vec![(0x38, 0), (0xE038, 0)],
        vec![(0x1E, 0x1D)],
        vec![(0x3A, 0), (0x3A, 0x01)],
    ] {
        assert!(keymap::check(&bad).is_err(), "{bad:?}");
    }
    let request = Request::Keymap(Some(vec![(0x3A, 0x1D)]));
    assert_eq!(elevate::decode(&elevate::encode(&request)), Some(request));
}

#[test]
fn modules_are_off_by_default_and_checked() {
    let launcher = Launcher::default();
    let mut keyboard = Keyboard::default();
    launcher.check().unwrap();
    keyboard.check().unwrap();
    assert!(modules::bindings(&launcher, &keyboard).is_empty());
    let binding = Binding {
        keys: "Ctrl+Alt+M".into(),
        action: Action::Mute,
    };
    keyboard.profiles[0].bindings = vec![binding.clone(), binding];
    assert!(keyboard.check().is_err(), "repeated shortcut");
}

#[test]
fn appearance_rules_are_part_of_the_engine() {
    let looks = privacy::settings()
        .iter()
        .filter(|s| s.category.starts_with("look-"))
        .count();
    assert_eq!(looks, 13);
}

#[test]
#[cfg_attr(ci, ignore = "describes a desktop computer")]
fn icons_are_valid_png_and_applications_are_listed() {
    let file = launcher::png(1, 1, &[1, 2, 3, 4]);
    assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&file[file.len() - 8..], b"IEND\xae\x42\x60\x82");
    assert_eq!(launcher::base64(b"Man!"), "TWFuIQ==");

    let apps = launcher::apps().unwrap();
    println!("apps {}", apps.len());
    assert!(apps.len() > 10);
    let icons = apps
        .iter()
        .take(10)
        .filter(|a| launcher::icon(&a.id).is_some())
        .count();
    println!("icons {icons}/10");
    assert!(icons >= 8);
    assert!(launcher::launch("not an application").is_err());
    println!(
        "key map {:?}",
        keymap::current().map(|v| v.and_then(|b| keymap::decode(&b)))
    );
}
