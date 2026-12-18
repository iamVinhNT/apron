//! Apron UI entry point. Owner: T10. Module list is contract (lead only).

mod ansi;
mod api;
mod app;
mod board;
mod form;
mod header;
#[allow(dead_code)] // Contract IconName keeps Log/Search variants for future use.
mod icons;
mod log_view;
mod sidebar;
mod view;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
