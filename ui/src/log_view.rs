//! Log viewer: tabs All | each process, ANSI colours, Ctrl+F search, errors-only
//! filter, scroll lock when the user scrolls up, copy, clear; renders only the
//! visible lines.
//!
//! Owner: T6.

use apron_shared::{LogLine, Project};
use leptos::prelude::*;

/// `lines` holds every kept line of the selected project, oldest first.
/// `on_clear` gets the process id of the open tab, or `None` for "Tất cả".
#[component]
pub fn LogView(
    project: Signal<Option<Project>>,
    lines: Signal<Vec<LogLine>>,
    on_clear: Callback<Option<String>>,
) -> impl IntoView {
    let _ = (project, on_clear);
    view! { <section class="log">{move || lines.with(|l| l.len())} " dòng"</section> }
}
