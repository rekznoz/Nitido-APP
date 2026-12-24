#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps_commands;
mod commands;
mod desktop;
mod maintenance_commands;
mod storage_commands;
mod tune_commands;

fn main() {
    // The elevated copy does its one job and exits without opening a window.
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() == Some(nitido_core::elevate::FLAG) {
        let code = arguments
            .next()
            .map_or(2, |request| nitido_core::elevate::perform(&request));
        std::process::exit(code);
    }

    // A second start only asks the running copy to show its window.
    let (show, shown) = std::sync::mpsc::channel();
    if !nitido_core::single::claim("NitidoShow", move || {
        let _ = show.send(());
    }) {
        return;
    }
    let background = std::env::args().any(|a| a == "--background");

    let state = match commands::AppState::open() {
        Ok(state) => std::sync::Arc::new(state),
        Err(error) => {
            eprintln!("Nitido could not start: {error}");
            std::process::exit(1);
        }
    };

    let data = state.data.clone();
    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            let handle = app.handle().clone();
            desktop::setup(&handle, data);
            // Without a resident module there would be nothing left to reach the program by.
            if !(background && desktop::stays_resident(&handle)) {
                desktop::show_main(&handle);
            }
            std::thread::spawn(move || {
                for () in shown {
                    desktop::show_main(&handle);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system_info,
            commands::metrics,
            commands::scan,
            commands::scan_files,
            commands::clean,
            commands::cancel,
            apps_commands::list_startup,
            apps_commands::set_startup,
            commands::history,
            commands::revert,
            commands::get_settings,
            commands::save_settings,
            commands::performance,
            commands::connections,
            commands::processes,
            commands::process_details,
            commands::end_process,
            commands::tune_process,
            commands::open_process_location,
            storage_commands::storage_roots,
            storage_commands::analyze_storage,
            storage_commands::storage_folder,
            storage_commands::storage_list,
            storage_commands::find_duplicates,
            storage_commands::recycle_items,
            storage_commands::reveal_item,
            storage_commands::exclude_folder,
            storage_commands::exclusions,
            storage_commands::remove_exclusion,
            storage_commands::export_storage,
            storage_commands::open_windows_tool,
            desktop::test_alert,
            desktop::start_with_windows,
            tune_commands::changes,
            tune_commands::save_reference,
            tune_commands::list_privacy,
            tune_commands::list_services,
            tune_commands::power_schemes,
            tune_commands::apply_changes,
            tune_commands::list_profiles,
            tune_commands::save_profile,
            tune_commands::delete_profile,
            maintenance_commands::maintenance_status,
            maintenance_commands::disk_health,
            maintenance_commands::list_drivers,
            maintenance_commands::recurring_errors,
            maintenance_commands::update_history,
            maintenance_commands::network_diagnosis,
            maintenance_commands::flush_dns,
            maintenance_commands::run_repair,
            maintenance_commands::battery_health,
            desktop::launcher_config,
            desktop::save_launcher,
            desktop::save_layout,
            desktop::set_start_with_windows,
            desktop::launcher_apps,
            desktop::launcher_icons,
            desktop::launcher_launch,
            desktop::close_launcher,
            desktop::open_launcher,
            desktop::keyboard_config,
            desktop::save_keyboard,
            desktop::set_keymap,
            apps_commands::list_apps,
            apps_commands::uninstall_apps,
            apps_commands::reinstall_app,
            apps_commands::app_leftovers,
            apps_commands::reveal_leftover,
            apps_commands::export_apps,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Nitido")
        .run(|app, event| {
            // Closing the windows keeps the program only while a module needs it; "Salir" sends a
            // code and always ends it.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                if desktop::stays_resident(app) {
                    api.prevent_exit();
                }
            }
        });
}
