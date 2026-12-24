//! The optional resident modules (launcher, keyboard, notices): shortcuts, tray icon, launcher
//! window and the commands that configure them. With all off, closing the window ends the program.
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use nitido_core::alerts::{self, Volume};
use nitido_core::elevate::{self, Request};
use nitido_core::history::{History, Operation};
use nitido_core::hotkeys::{self, Action, Listener};
use nitido_core::keymap::{self, Mapping};
use nitido_core::launcher::{self, App};
use nitido_core::modules::{self, Keyboard, Launcher, Layout};
use nitido_core::settings::Settings;
use nitido_core::{smart, system};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use winreg::enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE};
use winreg::RegKey;

use crate::commands::{blocking, lock, text, Shared};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Nitido";
const TRAY: &str = "nitido";

pub struct Desktop {
    data: PathBuf,
    listener: Listener,
    /// Shortcuts that another program already owns.
    failed: Mutex<Vec<String>>,
    icons: Mutex<HashMap<String, Option<String>>>,
}

fn launcher_file(data: &std::path::Path) -> PathBuf {
    data.join("launcher.json")
}

fn keyboard_file(data: &std::path::Path) -> PathBuf {
    data.join("keyboard.json")
}

impl Desktop {
    fn launcher(&self) -> Launcher {
        modules::load(&launcher_file(&self.data))
    }

    fn keyboard(&self) -> Keyboard {
        modules::load(&keyboard_file(&self.data))
    }

    fn settings(&self) -> Settings {
        Settings::load(&self.data.join("settings.json"))
    }

    fn resident(&self) -> bool {
        self.launcher().enabled || self.keyboard().enabled || self.settings().alerts
    }
}

/// Whether closing the last window should leave the program running.
pub fn stays_resident(app: &AppHandle) -> bool {
    app.try_state::<Desktop>().is_some_and(|d| d.resident())
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let Some(config) = app.config().app.windows.first().cloned() else {
        return;
    };
    if let Ok(builder) = WebviewWindowBuilder::from_config(app, &config) {
        let _ = builder.build();
    }
}

/// Opens the launcher full screen on the monitor under the pointer, or closes it if it is open.
pub fn toggle_launcher(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("launcher") {
        let _ = window.close();
        return;
    }
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten());
    let builder = WebviewWindowBuilder::new(app, "launcher", WebviewUrl::App("index.html".into()))
        .title("Nítido · Lanzador")
        .decorations(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .disable_drag_drop_handler()
        .visible(false);
    let Ok(window) = builder.build() else {
        return;
    };
    if let Some(monitor) = monitor {
        let _ = window.set_position(*monitor.position());
    }
    let _ = window.set_fullscreen(true);
    let _ = window.show();
    let _ = window.set_focus();
}

fn pressed(app: &AppHandle, action: &Action) {
    match action {
        Action::Launcher => {
            // Windows must be created outside the thread that owns the shortcuts.
            let app = app.clone();
            std::thread::spawn(move || toggle_launcher(&app));
        }
        Action::OpenApp(id) => {
            let id = id.clone();
            std::thread::spawn(move || launcher::launch(&id));
        }
        media => hotkeys::send_media(media),
    }
}

fn tray(app: &AppHandle, wanted: bool) -> tauri::Result<()> {
    if !wanted {
        app.remove_tray_by_id(TRAY);
        return Ok(());
    }
    if app.tray_by_id(TRAY).is_some() {
        return Ok(());
    }
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Abrir Nítido", true, None::<&str>)?,
            &MenuItem::with_id(app, "launcher", "Lanzador", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .tooltip("Nítido")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "launcher" => toggle_launcher(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                // With only notices on, there is no launcher to open.
                if app.state::<Desktop>().launcher().enabled {
                    toggle_launcher(app);
                } else {
                    show_main(app);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Registers the shortcuts of the enabled modules and shows or removes the tray icon.
pub fn apply(app: &AppHandle) {
    let desktop = app.state::<Desktop>();
    let (launcher, keyboard) = (desktop.launcher(), desktop.keyboard());
    let failed = desktop.listener.set(
        modules::bindings(&launcher, &keyboard),
        keyboard.excluded.clone(),
    );
    if let Ok(mut slot) = desktop.failed.lock() {
        *slot = failed;
    }
    let _ = tray(app, desktop.resident());
    if desktop.settings().alerts {
        let _ = alerts::register();
    } else {
        alerts::unregister();
    }
}

/// Looks for something to tell and tells what is new.
fn check(data: &std::path::Path, language: nitido_core::settings::Language) {
    let volumes: Vec<Volume> = system::fixed_drives()
        .into_iter()
        .map(|d| Volume {
            mount: d.mount.trim_end_matches('\\').to_string(),
            total: d.total,
            free: d.free,
        })
        .collect();
    let file = data.join("alerts.json");
    let told: BTreeSet<String> = modules::load(&file);
    let (new, mut remember) =
        alerts::fresh(alerts::current(&volumes, &smart::disks(), language), &told);
    for notice in &new {
        // A notice that could not be shown is tried again next time.
        if alerts::show(notice).is_err() {
            remember.remove(&notice.key);
        }
    }
    if let Ok(bytes) = serde_json::to_vec(&remember) {
        let _ = std::fs::write(&file, bytes);
    }
}

/// Checks a minute after notices are on, then every half hour, while the program runs.
fn watch(data: PathBuf) {
    std::thread::spawn(move || {
        let mut wait = Duration::from_secs(60);
        let mut waited = Duration::ZERO;
        let tick = Duration::from_secs(15);
        loop {
            std::thread::sleep(tick);
            let settings = Settings::load(&data.join("settings.json"));
            if !settings.alerts {
                (wait, waited) = (Duration::from_secs(60), Duration::ZERO);
                continue;
            }
            waited += tick;
            if waited >= wait {
                check(&data, settings.language);
                (wait, waited) = (Duration::from_secs(30 * 60), Duration::ZERO);
            }
        }
    });
}

pub fn setup(app: &AppHandle, data: PathBuf) {
    watch(data.clone());
    let handle = app.clone();
    app.manage(Desktop {
        data,
        listener: Listener::start(move |action| pressed(&handle, action)),
        failed: Mutex::new(Vec::new()),
        icons: Mutex::new(HashMap::new()),
    });
    apply(app);
}

fn starts_with_windows() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_QUERY_VALUE)
        .and_then(|k| k.get_value::<String, _>(RUN_NAME))
        .is_ok()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherView {
    config: Launcher,
    start_with_windows: bool,
    failed: Vec<String>,
}

#[tauri::command]
pub fn launcher_config(desktop: tauri::State<'_, Desktop>) -> Result<LauncherView, String> {
    Ok(LauncherView {
        config: desktop.launcher(),
        start_with_windows: starts_with_windows(),
        failed: lock(&desktop.failed)?.clone(),
    })
}

/// Saves everything but the layout, which the launcher window owns.
#[tauri::command]
pub async fn save_launcher(app: AppHandle, mut config: Launcher) -> Result<(), String> {
    let desktop = app.state::<Desktop>();
    config.layout = desktop.launcher().layout;
    config.check()?;
    modules::save(&launcher_file(&desktop.data), &config).map_err(text)?;
    apply(&app);
    Ok(())
}

#[tauri::command]
pub fn save_layout(desktop: tauri::State<'_, Desktop>, layout: Layout) -> Result<(), String> {
    let mut config = desktop.launcher();
    config.layout = layout;
    config.check()?;
    modules::save(&launcher_file(&desktop.data), &config).map_err(text)
}

/// Adds or removes this program in the current user's startup list, to run without a window.
#[tauri::command]
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)
        .map_err(text)?;
    if enabled {
        let program = std::env::current_exe().map_err(text)?;
        key.set_value(RUN_NAME, &format!("\"{}\" --background", program.display()))
            .map_err(text)
    } else {
        match key.delete_value(RUN_NAME) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other.map_err(text),
        }
    }
}

#[tauri::command]
pub async fn launcher_apps() -> Result<Vec<App>, String> {
    blocking(|| launcher::apps().map_err(|e| e.message())).await
}

#[tauri::command]
pub async fn launcher_icons(
    app: AppHandle,
    ids: Vec<String>,
) -> Result<HashMap<String, Option<String>>, String> {
    if ids.len() > 200 {
        return Err("too many icons".into());
    }
    blocking(move || {
        let desktop = app.state::<Desktop>();
        Ok(ids
            .into_iter()
            .map(|id| {
                let known = desktop.icons.lock().ok().and_then(|c| c.get(&id).cloned());
                let icon = known.unwrap_or_else(|| {
                    let icon = launcher::icon(&id);
                    if let Ok(mut cache) = desktop.icons.lock() {
                        cache.insert(id.clone(), icon.clone());
                    }
                    icon
                });
                (id, icon)
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn launcher_launch(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || launcher::launch(&id).map_err(text)).await?;
    close_launcher(app);
    Ok(())
}

#[tauri::command]
pub fn close_launcher(app: AppHandle) {
    if let Some(window) = app.get_webview_window("launcher") {
        let _ = window.close();
    }
}

#[tauri::command]
pub async fn open_launcher(app: AppHandle) {
    toggle_launcher(&app);
}

#[derive(Serialize)]
pub struct KeyboardView {
    config: Keyboard,
    failed: Vec<String>,
    /// Keys that can be remapped, and the map Windows has now.
    keys: Vec<(&'static str, u16)>,
    mapping: Option<Mapping>,
}

#[tauri::command]
pub fn keyboard_config(desktop: tauri::State<'_, Desktop>) -> Result<KeyboardView, String> {
    Ok(KeyboardView {
        config: desktop.keyboard(),
        failed: lock(&desktop.failed)?.clone(),
        keys: keymap::KEYS.to_vec(),
        mapping: keymap::current()
            .map_err(text)?
            .map(|bytes| keymap::decode(&bytes).unwrap_or_default()),
    })
}

#[tauri::command]
pub async fn save_keyboard(app: AppHandle, config: Keyboard) -> Result<(), String> {
    config.check()?;
    let desktop = app.state::<Desktop>();
    modules::save(&keyboard_file(&desktop.data), &config).map_err(text)?;
    apply(&app);
    Ok(())
}

/// Writes a new key map (or removes it) through UAC. Effective after restarting.
#[tauri::command]
pub async fn set_keymap(state: Shared<'_>, mapping: Option<Mapping>) -> Result<(), String> {
    if let Some(mapping) = &mapping {
        keymap::check(mapping).map_err(text)?;
    }
    let state = state.inner().clone();
    blocking(move || {
        let previous = keymap::current().map_err(text)?;
        let operation = Operation {
            kind: "keymap".into(),
            target: "keymap".into(),
            detail: mapping.as_ref().map_or(0, Vec::len).to_string(),
            reversible: true,
            previous: Some(serde_json::to_string(&previous).map_err(text)?),
            ..Default::default()
        };
        let wanted = mapping.as_deref().map(keymap::encode);
        elevate::run(&Request::Keymap(mapping)).map_err(text)?;
        if keymap::current().map_err(text)? != wanted {
            return Err("the change could not be verified".into());
        }
        lock(&state.history)?
            .add(&operation)
            .map(|_| ())
            .map_err(text)
    })
    .await
}

pub(crate) fn revert_keymap(history: &History, id: i64, json: &str) -> Result<(), String> {
    let previous: Option<Vec<u8>> = serde_json::from_str(json).map_err(text)?;
    elevate::run(&Request::RestoreKeymap(previous)).map_err(text)?;
    history.mark_reverted(id).map_err(text)
}

#[tauri::command]
pub async fn test_alert(state: Shared<'_>) -> Result<(), String> {
    let language = Settings::load(&state.data.join("settings.json")).language;
    blocking(move || {
        let (title, body) = match language {
            nitido_core::settings::Language::Es => {
                ("Aviso de prueba", "Así se verán los avisos de Nítido.")
            }
            nitido_core::settings::Language::En => {
                ("Test notice", "This is how Nítido's notices look.")
            }
        };
        alerts::register().map_err(text)?;
        alerts::show(&alerts::Notice {
            key: "test".into(),
            title: title.into(),
            body: body.into(),
        })
        .map_err(text)
    })
    .await
}

#[tauri::command]
pub fn start_with_windows() -> bool {
    starts_with_windows()
}
