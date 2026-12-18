//! Left sidebar: "Apron", run all / stop all, project rows, add button.
//!
//! Owner: T5.

use apron_shared::Snapshot;
use leptos::prelude::*;

/// Rows show the colour dot, name, "1/2", status (icon + word) and a quick
/// run/stop button; a row with an unseen change lights `#ffb000`.
#[component]
pub fn Sidebar(
    snapshot: Signal<Snapshot>,
    selected: RwSignal<Option<String>>,
    on_add: Callback<()>,
) -> impl IntoView {
    let _ = on_add;
    view! {
        <aside class="sidebar">
            <b>"Apron"</b>
            <ul>
                {move || {
                    snapshot
                        .get()
                        .projects
                        .into_iter()
                        .map(|p| {
                            let id = p.id.clone();
                            view! {
                                <li>
                                    <button
                                        type="button"
                                        on:click=move |_| selected.set(Some(id.clone()))
                                    >
                                        {p.name}
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()
                }}
            </ul>
        </aside>
    }
}
