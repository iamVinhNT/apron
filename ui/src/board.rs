//! The departures board: one row per process (start time, name, command, ports,
//! PID, status, stop/restart), sorted by start time.
//!
//! Owner: T6.

use apron_shared::{ProcessState, Project};
use leptos::prelude::*;

#[component]
pub fn Board(project: Signal<Option<Project>>, states: Signal<Vec<ProcessState>>) -> impl IntoView {
    let _ = states;
    view! {
        <section class="board">
            {move || project.get().map(|p| p.processes.len()).unwrap_or(0)}
            " process"
        </section>
    }
}
