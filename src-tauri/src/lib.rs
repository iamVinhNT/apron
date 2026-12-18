//! Apron backend: wiring only. Module bodies live in their own files.
//!
//! Contract file: only the lead changes it (module list, plugins, command list).

pub mod commands;
pub mod config;
pub mod logs;
pub mod orphans;
pub mod ports;
pub mod runner;
pub mod shell_env;
pub mod state;
pub mod tray;

use state::AppState;
use tauri::{Manager, WindowEvent};

pub fn run() {
    let config_dir = match config::config_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("apron: {e}");
            std::process::exit(1);
        }
    };

    let result = tauri::Builder::default()
        // Must be registered first: a second launch focuses the running window and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(AppState::new(config_dir))
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            state.set_tray_available(tray::setup(&handle));
            state.init(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                tray::on_close_requested(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::start_project,
            commands::stop_project,
            commands::restart_project,
            commands::start_process,
            commands::stop_process,
            commands::restart_process,
            commands::start_all,
            commands::stop_all,
            commands::mark_seen,
            commands::save_project,
            commands::delete_project,
            commands::pick_folder,
            commands::list_scripts,
            commands::subscribe_logs,
            commands::clear_logs,
            commands::open_web,
            commands::open_folder,
            commands::stop_port_holder,
        ])
        .run(tauri::generate_context!());

    if let Err(e) = result {
        eprintln!("apron: {e}");
        std::process::exit(1);
    }
}
