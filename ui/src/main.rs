//! Apron UI entry point. Owner: T10. Module list is contract (lead only).

// Contract items stay unused until T10 wires the UI to the backend; T10 removes this.
#![allow(dead_code)]

mod ansi;
mod api;
mod app;
mod board;
mod form;
mod icons;
mod log_view;
mod mock;
mod pass;
mod sidebar;
mod view;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
