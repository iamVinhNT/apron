//! Left sidebar: brand + run/stop all, 3-card summary, project rows, add button.

use crate::api;
use crate::header::{dot_class, start_project_with_confirm};
use crate::icons::{Icon, IconButton, IconName};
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

/// Counts `(running, stopped, needs_attention)` across all projects in `snap`.
pub(crate) fn summary_counts(snap: &Snapshot) -> (usize, usize, usize) {
    let mut running = 0;
    let mut stopped = 0;
    let mut attention = 0;

    for p in &snap.projects {
        let proj_states = view::states_of(p, &snap.processes);
        let any_active = proj_states.iter().any(|s| view::is_active(&s.status));
        let unseen = proj_states.iter().any(|s| s.unseen);
        let worst = primary_status(&proj_states);
        let needs_attention = unseen
            || matches!(
                worst,
                ProcessStatus::Failed { .. } | ProcessStatus::PortBusy { .. }
            );

        if any_active {
            running += 1;
        } else {
            stopped += 1;
        }
        if needs_attention {
            attention += 1;
        }
    }

    (running, stopped, attention)
}

#[component]
pub fn Sidebar(
    snapshot: Signal<Snapshot>,
    selected: RwSignal<Option<String>>,
    on_add: Callback<()>,
) -> impl IntoView {
    view! {
        <aside class="sidebar">
            <div class="sidebar-top">
                <b class="sidebar-title">
                    <span class="logo" aria-hidden="true"></span>
                    <span>"Apron"</span>
                </b>
                <IconButton
                    icon=IconName::Play
                    label="Chạy tất cả"
                    primary=true
                    on_click=Callback::new(|_| view::act(api::start_all()))
                />
                <IconButton
                    icon=IconName::Stop
                    label="Dừng tất cả"
                    danger=true
                    on_click=Callback::new(|_| view::act(api::stop_all()))
                />
            </div>

            {move || {
                let (running, stopped, attention) = snapshot.with(summary_counts);
                let att_cls = if attention > 0 { "n st-warn" } else { "n" };
                view! {
                    <div class="sum" aria-label="Tổng quan dự án">
                        <div>
                            <b class="n st-run">{running}</b>
                            <span>"đang chạy"</span>
                        </div>
                        <div>
                            <b class="n">{stopped}</b>
                            <span>"đã dừng"</span>
                        </div>
                        <div>
                            <b class=att_cls>{attention}</b>
                            <span>"cần xem"</span>
                        </div>
                    </div>
                }
            }}

            <Show when=move || snapshot.with(|s| s.config_error.is_some())>
                <div class="sidebar-error" role="alert">
                    <Icon name=IconName::Warn />
                    <span>{move || snapshot.with(|s| s.config_error.clone().unwrap_or_default())}</span>
                </div>
            </Show>

            <div class="sidebar-lbl">"Dự án"</div>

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
                                (true, true) => "proj on alert",
                                (false, true) => "proj alert",
                                (true, false) => "proj on",
                                (false, false) => "proj",
                            };

                            let st_class = format!("st {}", view::status_class(&worst));
                            let st_dot = dot_class(&worst);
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
                                        <span class="sw" style=format!("background:{color}") aria-hidden="true"></span>
                                        <span class="nm">{name}</span>
                                        <span class="c n">{count}</span>
                                        <small class=st_class title=st_title>
                                            <span class=st_dot aria-hidden="true"></span>
                                            <span>{st_word}</span>
                                        </small>
                                    </button>
                                    <div class="proj-act">
                                        {if any_active {
                                            view! {
                                                <IconButton
                                                    icon=IconName::Stop
                                                    label=act_label
                                                    danger=true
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

            <button type="button" class="sidebar-add" on:click=move |_| on_add.run(())>
                <Icon name=IconName::Add />
                <span>"Thêm dự án"</span>
            </button>
        </aside>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apron_shared::{Process, Project};
    use std::collections::BTreeMap;

    fn proj(id: &str, proc_id: &str) -> Project {
        Project {
            id: id.into(),
            name: id.into(),
            root_dir: format!("/tmp/{id}"),
            color: "#7aa2f7".into(),
            web_url: None,
            processes: vec![Process {
                id: proc_id.into(),
                name: proc_id.into(),
                command: "npm run dev".into(),
                cwd: None,
                ports: vec![],
                env: BTreeMap::new(),
                start_with_project: true,
            }],
        }
    }

    fn state(
        project_id: &str,
        process_id: &str,
        status: ProcessStatus,
        unseen: bool,
    ) -> ProcessState {
        ProcessState {
            project_id: project_id.into(),
            process_id: process_id.into(),
            status,
            pid: None,
            started_at: None,
            detected_ports: vec![],
            unseen,
            from_previous_session: false,
        }
    }

    #[test]
    fn summary_counts_running_stopped_and_attention() {
        let snap = Snapshot {
            projects: vec![
                proj("p1", "web"),
                proj("p2", "api"),
                proj("p3", "worker"),
                proj("p4", "docs"),
            ],
            processes: vec![
                state("p1", "web", ProcessStatus::Running, false),
                state("p2", "api", ProcessStatus::Stopped, false),
                state(
                    "p3",
                    "worker",
                    ProcessStatus::PortBusy {
                        port: 5273,
                        pid: 123,
                        name: "python3".into(),
                    },
                    false,
                ),
                state("p4", "docs", ProcessStatus::Failed { code: Some(1) }, true),
            ],
            ..Snapshot::default()
        };

        assert_eq!(summary_counts(&snap), (1, 3, 2));
    }

    #[test]
    fn summary_counts_unseen_running_project_needs_attention() {
        let snap = Snapshot {
            projects: vec![proj("p1", "web")],
            processes: vec![state("p1", "web", ProcessStatus::Running, true)],
            ..Snapshot::default()
        };

        assert_eq!(summary_counts(&snap), (1, 0, 1));
    }
}
