//! Tray icon and menu, hide-on-close, quit that stops every process first.
//!
//! Owner: T8. `lib.rs` calls `setup` once, `on_close_requested` for the main
//! window; `state` calls `refresh` after each state change.

use crate::state::AppState;
use apron_shared::{ProcessStatus, Snapshot};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, CloseRequestApi, Manager, Window, Wry};

const TRAY_ID: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_START_ALL: &str = "start_all";
const MENU_STOP_ALL: &str = "stop_all";
const MENU_QUIT: &str = "quit";
const START_PREFIX: &str = "start:";
const STOP_PREFIX: &str = "stop:";

static QUITTING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq, Eq)]
enum TrayEntry {
    Item { id: String, label: String },
    Separator,
}

/// Maps a [`Snapshot`] to the tray menu items and separators.
fn build_menu_entries(snapshot: &Snapshot) -> Vec<TrayEntry> {
    let mut entries = Vec::with_capacity(snapshot.projects.len() + 6);
    entries.push(TrayEntry::Item {
        id: MENU_OPEN.into(),
        label: "Mở Apron".into(),
    });

    for project in &snapshot.projects {
        let running = snapshot.processes.iter().any(|p| {
            p.project_id == project.id
                && matches!(p.status, ProcessStatus::Starting | ProcessStatus::Running)
        });
        let (prefix, verb) = if running {
            (STOP_PREFIX, "Dừng")
        } else {
            (START_PREFIX, "Chạy")
        };
        entries.push(TrayEntry::Item {
            id: format!("{prefix}{}", project.id),
            label: format!("{verb} {}", project.name),
        });
    }

    entries.push(TrayEntry::Separator);
    entries.push(TrayEntry::Item {
        id: MENU_START_ALL.into(),
        label: "Chạy tất cả".into(),
    });
    entries.push(TrayEntry::Item {
        id: MENU_STOP_ALL.into(),
        label: "Dừng tất cả".into(),
    });
    entries.push(TrayEntry::Separator);
    entries.push(TrayEntry::Item {
        id: MENU_QUIT.into(),
        label: "Thoát".into(),
    });

    entries
}

fn build_menu(app: &AppHandle, snapshot: &Snapshot) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for entry in build_menu_entries(snapshot) {
        match entry {
            TrayEntry::Item { id, label } => {
                let item = MenuItem::with_id(app, id, label, true, None::<&str>)?;
                menu.append(&item)?;
            }
            TrayEntry::Separator => {
                let sep = PredefinedMenuItem::separator(app)?;
                menu.append(&sep)?;
            }
        }
    }
    Ok(menu)
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn handle_menu_event(app: &AppHandle, id: &str) {
    match id {
        MENU_OPEN => show_main_window(app),
        MENU_START_ALL => {
            let handle = app.clone();
            std::thread::spawn(move || {
                let _ = handle.state::<AppState>().start_all();
            });
        }
        MENU_STOP_ALL => {
            let handle = app.clone();
            std::thread::spawn(move || {
                let _ = handle.state::<AppState>().stop_all();
            });
        }
        MENU_QUIT => quit(app),
        _ => {
            if let Some(project_id) = id.strip_prefix(START_PREFIX) {
                let project_id = project_id.to_owned();
                let handle = app.clone();
                std::thread::spawn(move || {
                    let _ = handle.state::<AppState>().start_project(&project_id);
                });
            } else if let Some(project_id) = id.strip_prefix(STOP_PREFIX) {
                let project_id = project_id.to_owned();
                let handle = app.clone();
                std::thread::spawn(move || {
                    let _ = handle.state::<AppState>().stop_project(&project_id);
                });
            }
        }
    }
}

/// Creates the tray icon and menu (open Apron, run/stop each project, run/stop
/// all, quit). Returns false when no tray could be created.
pub fn setup(app: &AppHandle) -> bool {
    let snapshot = app.state::<AppState>().snapshot();
    let menu = match build_menu(app, &snapshot) {
        Ok(menu) => menu,
        Err(e) => {
            eprintln!("apron: failed to build tray menu: {e}");
            return false;
        }
    };

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Apron")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            handle_menu_event(app, event.id().as_ref());
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    match builder.build(app) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("apron: failed to create tray icon: {e}");
            false
        }
    }
}

/// Rebuilds the per-project menu entries from the current state.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let snapshot = app.state::<AppState>().snapshot();
    if let Ok(menu) = build_menu(app, &snapshot) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// With a tray: hide the window instead of closing. Without one: stop every
/// process, then let the app exit.
pub fn on_close_requested(window: &Window, api: &CloseRequestApi) {
    let app = window.app_handle();
    if app.state::<AppState>().tray_available() {
        api.prevent_close();
        let _ = window.hide();
    } else {
        api.prevent_close();
        quit(app);
    }
}

/// Stops every process, then exits the app. Guarded against running twice.
pub fn quit(app: &AppHandle) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let _ = handle.state::<AppState>().stop_all();
        handle.exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use apron_shared::{Process, ProcessState, Project};

    fn sample_project(id: &str, name: &str) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
            root_dir: "/tmp".into(),
            color: "#7aa2f7".into(),
            web_url: None,
            processes: vec![Process {
                id: "dev".into(),
                name: "dev".into(),
                command: "echo ok".into(),
                cwd: None,
                ports: vec![],
                env: Default::default(),
                start_with_project: true,
            }],
        }
    }

    fn sample_process_state(project_id: &str, status: ProcessStatus) -> ProcessState {
        ProcessState {
            project_id: project_id.into(),
            process_id: "dev".into(),
            status,
            pid: None,
            started_at: None,
            detected_ports: vec![],
            from_previous_session: false,
            unseen: false,
        }
    }

    #[test]
    fn menu_entries_reflect_running_and_stopped_projects() {
        let snapshot = Snapshot {
            projects: vec![
                sample_project("p1", "english-study"),
                sample_project("p2", "kube-dojo"),
                sample_project("p3", "net-dojo"),
            ],
            processes: vec![
                sample_process_state("p1", ProcessStatus::Running),
                sample_process_state("p2", ProcessStatus::Starting),
                sample_process_state("p3", ProcessStatus::Stopped),
            ],
            ..Snapshot::default()
        };

        assert_eq!(
            build_menu_entries(&snapshot),
            vec![
                TrayEntry::Item {
                    id: "open".into(),
                    label: "Mở Apron".into(),
                },
                TrayEntry::Item {
                    id: "stop:p1".into(),
                    label: "Dừng english-study".into(),
                },
                TrayEntry::Item {
                    id: "stop:p2".into(),
                    label: "Dừng kube-dojo".into(),
                },
                TrayEntry::Item {
                    id: "start:p3".into(),
                    label: "Chạy net-dojo".into(),
                },
                TrayEntry::Separator,
                TrayEntry::Item {
                    id: "start_all".into(),
                    label: "Chạy tất cả".into(),
                },
                TrayEntry::Item {
                    id: "stop_all".into(),
                    label: "Dừng tất cả".into(),
                },
                TrayEntry::Separator,
                TrayEntry::Item {
                    id: "quit".into(),
                    label: "Thoát".into(),
                },
            ]
        );
    }

    #[test]
    fn menu_entries_for_empty_snapshot() {
        let entries = build_menu_entries(&Snapshot::default());
        assert_eq!(
            entries,
            vec![
                TrayEntry::Item {
                    id: "open".into(),
                    label: "Mở Apron".into(),
                },
                TrayEntry::Separator,
                TrayEntry::Item {
                    id: "start_all".into(),
                    label: "Chạy tất cả".into(),
                },
                TrayEntry::Item {
                    id: "stop_all".into(),
                    label: "Dừng tất cả".into(),
                },
                TrayEntry::Separator,
                TrayEntry::Item {
                    id: "quit".into(),
                    label: "Thoát".into(),
                },
            ]
        );
    }
}
