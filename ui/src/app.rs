//! Root component: holds the snapshot, the selected project, its log lines and
//! the form state, and lays out sidebar | pass + board + log.
//!
//! Owner: T10. Until T10 this renders `mock` data so UI workers can build in a
//! plain browser.

use crate::board::Board;
use crate::form::ProjectForm;
use crate::log_view::LogView;
use crate::pass::Pass;
use crate::sidebar::Sidebar;
use crate::view::ErrorSink;
use apron_shared::{LogLine, ProcessState, Project, Snapshot};
use leptos::prelude::*;

#[component]
pub fn App() -> impl IntoView {
    let errors = RwSignal::new(None::<String>);
    provide_context(ErrorSink(errors));

    let snapshot = RwSignal::new(crate::mock::snapshot());
    let selected = RwSignal::new(Some("english-study".to_string()));
    let lines = RwSignal::new(crate::mock::log_lines(5000));
    let form_open = RwSignal::new(false);

    let snap: Signal<Snapshot> = snapshot.into();
    let project = Signal::derive(move || -> Option<Project> {
        let id = selected.get()?;
        snapshot.with(|s| s.projects.iter().find(|p| p.id == id).cloned())
    });
    let states = Signal::derive(move || -> Vec<ProcessState> {
        let Some(id) = selected.get() else {
            return Vec::new();
        };
        snapshot.with(|s| {
            s.processes
                .iter()
                .filter(|p| p.project_id == id)
                .cloned()
                .collect()
        })
    });
    let log_lines: Signal<Vec<LogLine>> = lines.into();
    let home = Signal::derive(move || snapshot.with(|s| s.home.clone()));
    let needs_restart = Signal::derive(move || {
        let id = selected.get();
        snapshot.with(|s| id.is_some_and(|id| s.needs_restart.contains(&id)))
    });

    view! {
        <div class="app">
            <Sidebar snapshot=snap selected=selected on_add=Callback::new(move |_| form_open.set(true)) />
            <main class="detail">
                <Pass project=project states=states home=home needs_restart=needs_restart on_edit=Callback::new(move |_| form_open.set(true)) />
                <Board project=project states=states />
                <LogView project=project lines=log_lines on_clear=Callback::new(move |_| lines.set(Vec::new())) />
            </main>
            <Show when=move || form_open.get()>
                <ProjectForm
                    initial=project.get_untracked()
                    others=Vec::new()
                    running=false
                    on_close=Callback::new(move |_| form_open.set(false))
                />
            </Show>
            <Show when=move || errors.get().is_some()>
                <p class="error" role="alert">{move || errors.get().unwrap_or_default()}</p>
            </Show>
        </div>
    }
}
