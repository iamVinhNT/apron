//! Root component: holds the snapshot, the selected project, its log lines and
//! the form state, and lays out sidebar | pass + board + log.
//!
//! Owner: T10.

use crate::api;
use crate::board::Board;
use crate::form::ProjectForm;
use crate::log_view::LogView;
use crate::pass::Pass;
use crate::sidebar::Sidebar;
use crate::view::{self, ErrorSink};
use apron_shared::{LogLine, MAX_LOG_LINES, ProcessState, Project, Snapshot};
use leptos::prelude::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FormMode {
    Add,
    Edit,
}

fn push_capped(lines: &mut Vec<LogLine>, line: LogLine, max_per_proc: usize) {
    let count = lines
        .iter()
        .filter(|l| l.process_id == line.process_id)
        .count();
    if count >= max_per_proc
        && let Some(pos) = lines.iter().position(|l| l.process_id == line.process_id)
    {
        lines.remove(pos);
    }
    lines.push(line);
}

fn cap_per_process(lines: &mut Vec<LogLine>, max_per_proc: usize) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut keep = vec![false; lines.len()];
    for (idx, line) in lines.iter().enumerate().rev() {
        let count = counts.entry(line.process_id.clone()).or_insert(0);
        if *count < max_per_proc {
            *count += 1;
            keep[idx] = true;
        }
    }
    let mut idx = 0;
    lines.retain(|_| {
        let k = keep[idx];
        idx += 1;
        k
    });
}

fn apply_snapshot(
    snapshot: RwSignal<Snapshot>,
    selected: RwSignal<Option<String>>,
    errors: RwSignal<Option<String>>,
    next: Snapshot,
) {
    let current = selected.get_untracked();
    let next_selected = match current {
        Some(ref id) if next.projects.iter().any(|p| &p.id == id) => Some(id.clone()),
        _ => next.projects.first().map(|p| p.id.clone()),
    };

    let open_unseen = next_selected.as_ref().is_some_and(|id| {
        next.processes
            .iter()
            .any(|ps| &ps.project_id == id && ps.unseen)
    });

    snapshot.set(next);
    if selected.get_untracked() != next_selected {
        selected.set(next_selected);
    } else if open_unseen && let Some(id) = next_selected {
        leptos::task::spawn_local(async move {
            if let Err(e) = api::mark_seen(&id).await {
                errors.set(Some(e));
            }
        });
    }
}

#[component]
pub fn App() -> impl IntoView {
    if !api::in_tauri() {
        return view! {
            <div class="not-tauri" role="alert">
                <h1>"Apron"</h1>
                <p>"Không tìm thấy backend Tauri. Hãy chạy ứng dụng qua Tauri (cargo tauri dev hoặc bản cài đặt)."</p>
            </div>
        }
        .into_any();
    }

    let errors = RwSignal::new(None::<String>);
    provide_context(ErrorSink(errors));

    let snapshot = RwSignal::new(Snapshot::default());
    let selected = RwSignal::new(None::<String>);
    let lines = RwSignal::new(Vec::<LogLine>::new());
    let form_mode = RwSignal::new(None::<FormMode>);
    let sub_gen = Rc::new(Cell::new(0_u64));

    // Initial snapshot + live state listener.
    leptos::task::spawn_local(async move {
        if let Err(e) = api::listen_state(move |next| {
            apply_snapshot(snapshot, selected, errors, next);
        })
        .await
        {
            errors.set(Some(e));
        }

        match api::get_snapshot().await {
            Ok(initial) => apply_snapshot(snapshot, selected, errors, initial),
            Err(e) => errors.set(Some(e)),
        }
    });

    // Mark seen and subscribe to logs whenever the selected project changes.
    let sub_gen_effect = Rc::clone(&sub_gen);
    Effect::new(move |_| {
        let sel = selected.get();
        let sub_id = sub_gen_effect.get().wrapping_add(1);
        sub_gen_effect.set(sub_id);
        lines.set(Vec::new());

        let Some(id) = sel else {
            return;
        };

        let gen_ref = Rc::clone(&sub_gen_effect);
        leptos::task::spawn_local(async move {
            if let Err(e) = api::mark_seen(&id).await {
                errors.set(Some(e));
            }

            let gen_cb = Rc::clone(&gen_ref);
            let res = api::subscribe_logs(&id, move |line| {
                if gen_cb.get() != sub_id {
                    return;
                }
                lines.update(|buf| push_capped(buf, line, MAX_LOG_LINES));
            })
            .await;

            if gen_ref.get() != sub_id {
                return;
            }

            match res {
                Ok(mut backlog) => {
                    lines.update(|buf| {
                        if buf.is_empty() {
                            cap_per_process(&mut backlog, MAX_LOG_LINES);
                            *buf = backlog;
                        } else {
                            let tail = std::mem::take(buf);
                            backlog.extend(tail);
                            cap_per_process(&mut backlog, MAX_LOG_LINES);
                            *buf = backlog;
                        }
                    });
                }
                Err(e) => errors.set(Some(e)),
            }
        });
    });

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

    let on_clear = Callback::new(move |proc_id: Option<String>| {
        let Some(proj_id) = selected.get_untracked() else {
            return;
        };
        leptos::task::spawn_local(async move {
            match api::clear_logs(&proj_id, proc_id.as_deref()).await {
                Ok(()) => {
                    if let Some(pid) = proc_id {
                        lines.update(|buf| buf.retain(|l| l.process_id != pid));
                    } else {
                        lines.set(Vec::new());
                    }
                }
                Err(e) => errors.set(Some(e)),
            }
        });
    });

    view! {
        <div class="app">
            <Sidebar
                snapshot=snap
                selected=selected
                on_add=Callback::new(move |_| form_mode.set(Some(FormMode::Add)))
            />
            <main class="detail">
                <Show when=move || errors.get().is_some()>
                    <div class="app-error" role="alert">
                        <span>{move || errors.get().unwrap_or_default()}</span>
                        <button
                            type="button"
                            class="app-error-close"
                            aria-label="Đóng thông báo lỗi"
                            title="Đóng thông báo lỗi"
                            on:click=move |_| errors.set(None)
                        >
                            "×"
                        </button>
                    </div>
                </Show>
                <Pass
                    project=project
                    states=states
                    home=home
                    needs_restart=needs_restart
                    on_edit=Callback::new(move |_| form_mode.set(Some(FormMode::Edit)))
                />
                <Board project=project states=states />
                <LogView project=project lines=log_lines on_clear=on_clear />
            </main>
            <Show when=move || form_mode.get().is_some()>
                {move || {
                    let mode = form_mode.get_untracked();
                    let initial = if mode == Some(FormMode::Edit) {
                        project.get_untracked()
                    } else {
                        None
                    };
                    let edited_id = initial.as_ref().map(|p| p.id.clone());
                    let others = snapshot.with_untracked(|s| {
                        s.projects
                            .iter()
                            .filter(|p| edited_id.as_deref() != Some(p.id.as_str()))
                            .cloned()
                            .collect::<Vec<_>>()
                    });
                    let running = edited_id.as_deref().is_some_and(|id| {
                        snapshot.with_untracked(|s| {
                            s.processes
                                .iter()
                                .any(|ps| ps.project_id == id && view::is_active(&ps.status))
                        })
                    });
                    view! {
                        <ProjectForm
                            initial=initial
                            others=others
                            running=running
                            on_close=Callback::new(move |_| form_mode.set(None))
                        />
                    }
                }}
            </Show>
        </div>
    }
    .into_any()
}
