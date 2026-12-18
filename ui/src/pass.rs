//! The boarding pass at the top of the detail pane: name + status, cells for
//! ports, process count, uptime, folder; the stub holds the start command and actions.
//!
//! Owner: T5.

use apron_shared::{ProcessState, Project};
use leptos::prelude::*;

#[component]
pub fn Pass(
    project: Signal<Option<Project>>,
    states: Signal<Vec<ProcessState>>,
    on_edit: Callback<()>,
) -> impl IntoView {
    let _ = (states, on_edit);
    view! {
        <section class="pass">
            <h1>{move || project.get().map(|p| p.name).unwrap_or_default()}</h1>
        </section>
    }
}
