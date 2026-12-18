//! Tray icon and menu, hide-on-close, quit that stops every process first.
//!
//! Owner: T8. `lib.rs` calls `setup` once, `on_close_requested` for the main
//! window; `state` calls `refresh` after each state change.

use tauri::{AppHandle, CloseRequestApi, Window};

/// Creates the tray icon and menu (open Apron, run/stop each project, run/stop
/// all, quit). Returns false when no tray could be created.
pub fn setup(app: &AppHandle) -> bool {
    let _ = app;
    false
}

/// Rebuilds the per-project menu entries from the current state.
pub fn refresh(app: &AppHandle) {
    let _ = app;
}

/// With a tray: hide the window instead of closing. Without one: stop every
/// process, then let the app exit.
pub fn on_close_requested(window: &Window, api: &CloseRequestApi) {
    let _ = (window, api);
}

/// Stops every process, then exits the app.
pub fn quit(app: &AppHandle) {
    app.exit(0);
}
