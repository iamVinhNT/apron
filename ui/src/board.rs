//! The departures board: one row per process (start time, name, command, ports,
//! PID, status, stop/restart), sorted by start time.
//!
//! Owner: T6.

use crate::api;
use crate::icons::{Icon, IconButton, IconName};
use crate::view;
use apron_shared::{Process, ProcessState, ProcessStatus, Project};
use leptos::prelude::*;

struct RowData {
    idx: usize,
    process: Process,
    state: Option<ProcessState>,
}

fn sorted_rows(project: &Project, states: &[ProcessState]) -> Vec<RowData> {
    let mut rows: Vec<RowData> = project
        .processes
        .iter()
        .enumerate()
        .map(|(idx, proc)| {
            let state = states
                .iter()
                .find(|s| s.project_id == project.id && s.process_id == proc.id)
                .cloned();
            RowData {
                idx,
                process: proc.clone(),
                state,
            }
        })
        .collect();

    rows.sort_by(|a, b| {
        let a_active = a.state.as_ref().is_some_and(|s| view::is_active(&s.status));
        let b_active = b.state.as_ref().is_some_and(|s| view::is_active(&s.status));
        b_active.cmp(&a_active).then_with(|| {
            if a_active {
                let sa = a
                    .state
                    .as_ref()
                    .and_then(|s| s.started_at)
                    .unwrap_or(u64::MAX);
                let sb = b
                    .state
                    .as_ref()
                    .and_then(|s| s.started_at)
                    .unwrap_or(u64::MAX);
                sa.cmp(&sb).then(a.idx.cmp(&b.idx))
            } else {
                a.idx.cmp(&b.idx)
            }
        })
    });
    rows
}

fn start_with_port_check(project_id: String, process_id: String, status: &ProcessStatus) {
    if let ProcessStatus::PortBusy { port, pid, name } = status {
        let msg =
            format!("Cổng {port} đang bị {name} (PID {pid}) chiếm. Dừng process đó rồi chạy?");
        if !view::confirm(&msg) {
            return;
        }
        view::act(async move {
            api::stop_port_holder(&project_id, &process_id).await?;
            api::start_process(&project_id, &process_id).await
        });
    } else {
        view::act(async move { api::start_process(&project_id, &process_id).await });
    }
}

#[component]
pub fn Board(project: Signal<Option<Project>>, states: Signal<Vec<ProcessState>>) -> impl IntoView {
    view! {
        <section class="board" role="table" aria-label="Bảng process">
            <div class="bh lb" role="row">
                <span role="columnheader">"Giờ chạy"</span>
                <span role="columnheader">"Process"</span>
                <span role="columnheader">"Lệnh"</span>
                <span role="columnheader">"Cổng"</span>
                <span role="columnheader">"PID"</span>
                <span role="columnheader">"Trạng thái"</span>
                <span role="columnheader"><span class="sr-only">"Hành động"</span></span>
            </div>
            {move || {
                let Some(proj) = project.get() else {
                    return view! {
                        <div class="br empty" role="row">
                            <span role="cell">"Chọn một dự án để xem danh sách process."</span>
                        </div>
                    }
                    .into_any();
                };
                let all_states = states.get();
                let rows = sorted_rows(&proj, &all_states);
                if rows.is_empty() {
                    return view! {
                        <div class="br empty" role="row">
                            <span role="cell">"Dự án chưa có process nào."</span>
                        </div>
                    }
                    .into_any();
                }

                rows.into_iter()
                    .map(|row| {
                        let proj_id = proj.id.clone();
                        let proc_id = row.process.id.clone();
                        let state = row.state;
                        let status = state
                            .as_ref()
                            .map(|s| s.status.clone())
                            .unwrap_or(ProcessStatus::Stopped);
                        let unseen = state.as_ref().is_some_and(|s| s.unseen);
                        let from_prev = state.as_ref().is_some_and(|s| s.from_previous_session);
                        let active = view::is_active(&status);
                        let started = if active {
                            state
                                .as_ref()
                                .and_then(|s| s.started_at)
                                .map(view::fmt_clock)
                        } else {
                            None
                        }
                        .unwrap_or_else(|| "—".into());
                        let ports = view::shown_ports(&row.process.ports, state.as_ref());
                        let ports_str = if ports.is_empty() {
                            "—".into()
                        } else {
                            ports
                                .iter()
                                .map(u16::to_string)
                                .collect::<Vec<_>>()
                                .join(" · ")
                        };
                        let pid_str = state
                            .as_ref()
                            .and_then(|s| s.pid)
                            .map(|p| p.to_string())
                            .unwrap_or_else(|| "—".into());

                        let st_class = view::status_class(&status);
                        let st_icon = view::status_icon(&status);
                        let st_label = view::status_label(&status);
                        let st_title = st_label.clone();
                        let row_class = if unseen { "br alert" } else { "br" };

                        let p1 = proj_id.clone();
                        let r1 = proc_id.clone();
                        let st1 = status.clone();
                        let p2 = proj_id.clone();
                        let r2 = proc_id.clone();
                        let st2 = status.clone();

                        let cmd_title = row.process.command.clone();
                        let cmd_text = row.process.command;

                        view! {
                            <div class=row_class role="row">
                                <span class="n" role="cell">{started}</span>
                                <span class="proc-cell" role="cell">
                                    <b>{row.process.name}</b>
                                    {from_prev.then(|| view! {
                                        <span class="prev-note">"từ phiên trước, không có log"</span>
                                    })}
                                </span>
                                <span class="mono cmd" role="cell" title=cmd_title>
                                    {cmd_text}
                                </span>
                                <span class="v n" role="cell">{ports_str}</span>
                                <span class="n" role="cell">{pid_str}</span>
                                <span class=format!("status-cell {st_class}") role="cell" title=st_title>
                                    <Icon name=st_icon class="st-icon" />
                                    <span>{st_label}</span>
                                </span>
                                <span class="acts" role="cell">
                                    {if active {
                                        view! {
                                            <IconButton
                                                icon=IconName::Stop
                                                label="Dừng"
                                                danger=true
                                                on_click=Callback::new(move |_| {
                                                    let p = p1.clone();
                                                    let r = r1.clone();
                                                    view::act(async move { api::stop_process(&p, &r).await });
                                                })
                                            />
                                        }
                                        .into_any()
                                    } else {
                                        view! {
                                            <IconButton
                                                icon=IconName::Play
                                                label="Chạy"
                                                primary=true
                                                on_click=Callback::new(move |_| {
                                                    start_with_port_check(p1.clone(), r1.clone(), &st1);
                                                })
                                            />
                                        }
                                        .into_any()
                                    }}
                                    <IconButton
                                        icon=IconName::Restart
                                        label="Chạy lại"
                                        on_click=Callback::new(move |_| {
                                            if matches!(st2, ProcessStatus::PortBusy { .. }) {
                                                start_with_port_check(p2.clone(), r2.clone(), &st2);
                                            } else {
                                                let p = p2.clone();
                                                let r = r2.clone();
                                                view::act(async move { api::restart_process(&p, &r).await });
                                            }
                                        })
                                    />
                                </span>
                            </div>
                        }
                    })
                    .collect_view()
                    .into_any()
            }}
        </section>
    }
}
