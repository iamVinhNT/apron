//! Left sidebar: "Apron", run all / stop all, project rows, add button.
//!
//! Owner: T5.

use crate::api;
use crate::icons::{Icon, IconButton, IconName};
use crate::pass::start_project_with_confirm;
use crate::view;
use apron_shared::{ProcessState, ProcessStatus, Snapshot};
use leptos::prelude::*;

fn status_priority(status: &ProcessStatus) -> u8 {
    match status {
        ProcessStatus::Failed { .. } => 5,
        ProcessStatus::PortBusy { .. } => 4,
        ProcessStatus::Starting => 3,
        ProcessStatus::Running => 2,
        ProcessStatus::Done => 1,
        ProcessStatus::Stopped => 0,
    }
}

pub(crate) fn primary_status(states: &[&ProcessState]) -> ProcessStatus {
    states
        .iter()
        .max_by_key(|s| status_priority(&s.status))
        .map(|s| s.status.clone())
        .unwrap_or(ProcessStatus::Stopped)
}

/// Rows show the colour dot, name, "1/2", status (icon + word) and a quick
/// run/stop button; a row with an unseen change lights `#ffb000`.
#[component]
pub fn Sidebar(
    snapshot: Signal<Snapshot>,
    selected: RwSignal<Option<String>>,
    on_add: Callback<()>,
) -> impl IntoView {
    view! {
        <aside class="sidebar">
            <div class="sidebar-top">
                <b class="sidebar-title">"Apron"</b>
                <IconButton
                    icon=IconName::Play
                    label="Chạy tất cả"
                    primary=true
                    on_click=Callback::new(|_| view::act(api::start_all()))
                />
                <IconButton
                    icon=IconName::Stop
                    label="Dừng tất cả"
                    on_click=Callback::new(|_| view::act(api::stop_all()))
                />
            </div>

            <Show when=move || snapshot.with(|s| s.config_error.is_some())>
                <div class="sidebar-error" role="alert">
                    <Icon name=IconName::Warn />
                    <span>{move || snapshot.with(|s| s.config_error.clone().unwrap_or_default())}</span>
                </div>
            </Show>

            <ul class="proj-list">
                {move || {
                    let snap = snapshot.get();
                    let cur_selected = selected.get();
                    snap.projects
                        .iter()
                        .map(|p| {
                            let id = p.id.clone();
                            let name = p.name.clone();
                            let color = p.color.clone();
                            let proj_states: Vec<ProcessState> = view::states_of(p, &snap.processes)
                                .into_iter()
                                .cloned()
                                .collect();
                            let state_refs: Vec<&ProcessState> = proj_states.iter().collect();
                            let count = view::running_count(p, &snap.processes);
                            let unseen = view::project_unseen(p, &snap.processes);
                            let worst = primary_status(&state_refs);
                            let any_active = proj_states.iter().any(|s| view::is_active(&s.status));
                            let is_sel = cur_selected.as_deref() == Some(id.as_str());

                            let row_class = match (is_sel, unseen) {
                                (true, true) => "proj sel alert",
                                (false, true) => "proj alert",
                                (true, false) => "proj sel",
                                (false, false) => "proj",
                            };

                            let st_class = format!("st {}", view::status_class(&worst));
                            let st_icon = view::status_icon(&worst);
                            let st_word = view::status_label(&worst);
                            let st_title = st_word.clone();

                            let sel_id = id.clone();
                            let act_id = id.clone();
                            let act_states = proj_states;
                            let act_label = if any_active {
                                format!("Dừng {name}")
                            } else {
                                format!("Chạy {name}")
                            };

                            view! {
                                <li class=row_class>
                                    <button
                                        type="button"
                                        class="proj-select"
                                        aria-current=if is_sel { Some("true") } else { None }
                                        on:click=move |_| selected.set(Some(sel_id.clone()))
                                    >
                                        <span class="nm-wrap">
                                            <span class="dot" style=format!("background:{color}") aria-hidden="true"></span>
                                            <span class="nm">{name}</span>
                                        </span>
                                        <span class="n">{count}</span>
                                        <span class=st_class title=st_title>
                                            <Icon name=st_icon class="st-i" />
                                            <span>{st_word}</span>
                                        </span>
                                    </button>
                                    <div class="proj-act">
                                        {if any_active {
                                            view! {
                                                <IconButton
                                                    icon=IconName::Stop
                                                    label=act_label
                                                    on_click=Callback::new(move |_| {
                                                        let id = act_id.clone();
                                                        view::act(async move { api::stop_project(&id).await });
                                                    })
                                                />
                                            }
                                            .into_any()
                                        } else {
                                            view! {
                                                <IconButton
                                                    icon=IconName::Play
                                                    label=act_label
                                                    on_click=Callback::new(move |_| {
                                                        start_project_with_confirm(act_id.clone(), act_states.clone());
                                                    })
                                                />
                                            }
                                            .into_any()
                                        }}
                                    </div>
                                </li>
                            }
                        })
                        .collect_view()
                }}
            </ul>

            <div class="sidebar-add">
                <IconButton icon=IconName::Add label="Thêm dự án" on_click=on_add />
            </div>
        </aside>
    }
}
