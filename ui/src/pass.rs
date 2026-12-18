//! The boarding pass at the top of the detail pane: name + status, cells for
//! ports, process count, uptime, folder; the stub holds the start command and actions.
//!
//! Owner: T5.

use apron_shared::{ProcessState, Project};
use leptos::prelude::*;

/// `home` shortens the folder to `~/…`; `needs_restart` shows "chạy lại để áp dụng".
#[component]
pub fn Pass(
    project: Signal<Option<Project>>,
    states: Signal<Vec<ProcessState>>,
    home: Signal<String>,
    needs_restart: Signal<bool>,
    on_edit: Callback<()>,
) -> impl IntoView {
    let _ = (states, home, needs_restart, on_edit);
    view! {
        <section class="pass">
            <h1>{move || project.get().map(|p| p.name).unwrap_or_default()}</h1>
        </section>
    }
}
