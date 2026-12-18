//! Detail header and 4-card stats row: project mark, name, status pill,
//! shortened folder, action buttons with text + icon, and Process/Port/Uptime/Folder stats.

use crate::api;
use crate::icons::{Icon, IconName};
use crate::sidebar::primary_status;
use crate::view;
use apron_shared::{ProcessState, ProcessStatus, Project};
use leptos::prelude::*;
use std::time::Duration;

/// Confirms stopping any outside process holding a declared port, then starts the project.
pub(crate) fn start_project_with_confirm(project_id: String, states: Vec<ProcessState>) {
    let busy: Vec<(String, u16, u32, String)> = states
        .into_iter()
        .filter_map(|s| match s.status {
            ProcessStatus::PortBusy { port, pid, name } => Some((s.process_id, port, pid, name)),
            _ => None,
        })
        .collect();

    if !busy.is_empty() {
        let (_, port, pid, name) = &busy[0];
        let msg =
            format!("Cổng {port} đang bị {name} (PID {pid}) chiếm. Dừng process đó rồi chạy?");
        if !view::confirm(&msg) {
            return;
        }
    }

    view::act(async move {
        for (process_id, _, _, _) in busy {
            api::stop_port_holder(&project_id, &process_id).await?;
        }
        api::start_project(&project_id).await
    });
}

fn pill_class(status: &ProcessStatus) -> &'static str {
    match status {
        ProcessStatus::Starting | ProcessStatus::Running => "pill pill-run",
        ProcessStatus::Failed { .. } => "pill pill-err",
        ProcessStatus::PortBusy { .. } => "pill pill-warn",
        ProcessStatus::Stopped | ProcessStatus::Done => "pill pill-stop",
    }
}

pub(crate) fn dot_class(status: &ProcessStatus) -> &'static str {
    match status {
        ProcessStatus::Starting | ProcessStatus::Running => "dot d-run",
        ProcessStatus::Failed { .. } => "dot d-err",
        ProcessStatus::PortBusy { .. } => "dot d-warn",
        ProcessStatus::Stopped | ProcessStatus::Done => "dot d-off",
    }
}

/// Picks dark or light ink for the project color square so the initial always has >= 4.5:1 contrast.
fn mark_fg(hex: &str) -> &'static str {
    let hex = hex.trim_start_matches('#');
    if hex.len() != 6 {
        return "#0e0f13";
    }
    let Ok(r) = u8::from_str_radix(&hex[0..2], 16) else {
        return "#0e0f13";
    };
    let Ok(g) = u8::from_str_radix(&hex[2..4], 16) else {
        return "#0e0f13";
    };
    let Ok(b) = u8::from_str_radix(&hex[4..6], 16) else {
        return "#0e0f13";
    };
    let lum =
        0.2126 * (r as f64 / 255.0) + 0.7152 * (g as f64 / 255.0) + 0.0722 * (b as f64 / 255.0);
    if lum > 0.38 { "#0e0f13" } else { "#eceef3" }
}

#[component]
pub fn Header(
    project: Signal<Option<Project>>,
    states: Signal<Vec<ProcessState>>,
    home: Signal<String>,
    needs_restart: Signal<bool>,
    on_edit: Callback<()>,
) -> impl IntoView {
    let now = RwSignal::new(view::now_ms());
    set_interval(move || now.set(view::now_ms()), Duration::from_secs(1));

    view! {
        {move || {
            let Some(p) = project.get() else {
                return view! {
                    <section class="head head-empty">
                        <p>"Chọn một dự án ở danh sách bên trái hoặc thêm dự án mới."</p>
                    </section>
                }
                .into_any();
            };

            let st = states.get();
            let state_refs: Vec<&ProcessState> = view::states_of(&p, &st);
            let worst = primary_status(&state_refs);
            let any_active = state_refs.iter().any(|s| view::is_active(&s.status));
            let any_prev_session = state_refs.iter().any(|s| s.from_previous_session);
            let earliest_started = state_refs
                .iter()
                .filter(|s| view::is_active(&s.status))
                .filter_map(|s| s.started_at)
                .min();

            let uptime_text = earliest_started
                .map(|ts| view::fmt_uptime(now.get().saturating_sub(ts)))
                .unwrap_or_else(|| "—".to_string());

            let active_count = state_refs.iter().filter(|s| view::is_active(&s.status)).count();
            let count_text = format!("{active_count} / {}", p.processes.len());
            let home_val = home.get();
            let dir_text = view::short_path(&p.root_dir, Some(home_val.as_str()));
            let dir_title = dir_text.clone();
            let dir_text_stat = dir_text.clone();
            let dir_stat_title = dir_text.clone();

            let mut all_ports: Vec<u16> = Vec::new();
            for proc in &p.processes {
                let proc_state = st.iter().find(|s| s.process_id == proc.id);
                for port in view::shown_ports(&proc.ports, proc_state) {
                    if !all_ports.contains(&port) {
                        all_ports.push(port);
                    }
                }
            }
            let ports_text = if all_ports.is_empty() {
                "—".to_string()
            } else {
                all_ports
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(" · ")
            };

            let initial = p
                .name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "?".to_string());
            let mark_style = format!("background:{};color:{}", p.color, mark_fg(&p.color));

            let id_run = p.id.clone();
            let id_restart = p.id.clone();
            let id_web = p.id.clone();
            let id_dir = p.id.clone();
            let st_for_run = st.clone();

            view! {
                <>
                    <section class="head">
                        <div class="title">
                            <span class="mark" style=mark_style aria-hidden="true">{initial}</span>
                            <div class="title-body">
                                <h1>{p.name}</h1>
                                <div class="meta">
                                    <span class=pill_class(&worst)>
                                        <span class=dot_class(&worst) aria-hidden="true"></span>
                                        <span>{view::status_label(&worst)}</span>
                                    </span>
                                    <span class="meta-dir" title=dir_title>{dir_text}</span>
                                    <Show when=move || needs_restart.get()>
                                        <span class="head-note">"chạy lại để áp dụng"</span>
                                    </Show>
                                    {any_prev_session.then(|| view! {
                                        <span class="head-note">"từ phiên trước, không có log"</span>
                                    })}
                                </div>
                            </div>
                        </div>

                        <div class="head-acts">
                            <button
                                type="button"
                                class="btn"
                                on:click=move |_| {
                                    let id = id_web.clone();
                                    view::act(async move { api::open_web(&id).await });
                                }
                            >
                                <Icon name=IconName::Web />
                                <span>"Mở web"</span>
                            </button>
                            <button
                                type="button"
                                class="btn"
                                on:click=move |_| {
                                    let id = id_dir.clone();
                                    view::act(async move { api::open_folder(&id).await });
                                }
                            >
                                <Icon name=IconName::Folder />
                                <span>"Thư mục"</span>
                            </button>
                            <button
                                type="button"
                                class="btn"
                                on:click=move |_| {
                                    let id = id_restart.clone();
                                    view::act(async move { api::restart_project(&id).await });
                                }
                            >
                                <Icon name=IconName::Restart />
                                <span>"Chạy lại"</span>
                            </button>
                            {if any_active {
                                view! {
                                    <button
                                        type="button"
                                        class="btn btn-danger"
                                        on:click=move |_| {
                                            let id = id_run.clone();
                                            view::act(async move { api::stop_project(&id).await });
                                        }
                                    >
                                        <Icon name=IconName::Stop />
                                        <span>"Dừng"</span>
                                    </button>
                                }
                                .into_any()
                            } else {
                                view! {
                                    <button
                                        type="button"
                                        class="btn btn-primary"
                                        on:click=move |_| {
                                            start_project_with_confirm(id_run.clone(), st_for_run.clone());
                                        }
                                    >
                                        <Icon name=IconName::Play />
                                        <span>"Chạy"</span>
                                    </button>
                                }
                                .into_any()
                            }}
                            <button
                                type="button"
                                class="btn"
                                on:click=move |_| on_edit.run(())
                            >
                                <Icon name=IconName::Edit />
                                <span>"Sửa"</span>
                            </button>
                        </div>
                    </section>

                    <div class="stats">
                        <div class="st-card">
                            <span class="st-lbl">"Process"</span>
                            <b class="st-val n">{count_text}</b>
                        </div>
                        <div class="st-card">
                            <span class="st-lbl">"Cổng"</span>
                            <b class="st-val n">{ports_text}</b>
                        </div>
                        <div class="st-card">
                            <span class="st-lbl">"Uptime"</span>
                            <b class="st-val n">{uptime_text}</b>
                        </div>
                        <div class="st-card">
                            <span class="st-lbl">"Thư mục"</span>
                            <b class="st-val st-dir" title=dir_stat_title>{dir_text_stat}</b>
                        </div>
                    </div>
                </>
            }
            .into_any()
        }}
    }
}
