//! The boarding pass at the top of the detail pane: name + status, cells for
//! ports, process count, uptime, folder; the stub holds the start command and actions.
//!
//! Owner: T5.

use crate::api;
use crate::icons::{Icon, IconButton, IconName};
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

fn pass_status_icon_class(status: &ProcessStatus) -> &'static str {
    match status {
        ProcessStatus::Starting | ProcessStatus::Running => "pass-st-run",
        ProcessStatus::Failed { .. } => "pass-st-err",
        ProcessStatus::PortBusy { .. } => "pass-st-warn",
        ProcessStatus::Stopped | ProcessStatus::Done => "pass-st-stop",
    }
}

/// `home` shortens the folder to `~/…`; `needs_restart` shows "chạy lại để áp dụng".
#[component]
pub fn Pass(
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
                    <section class="pass pass-empty">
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

            let count_text = view::running_count(&p, &st);
            let home_val = home.get();
            let dir_text = view::short_path(&p.root_dir, Some(home_val.as_str()));

            let port_cells: Vec<(String, String)> = p
                .processes
                .iter()
                .filter_map(|proc| {
                    let proc_state = st.iter().find(|s| s.process_id == proc.id);
                    let ports = view::shown_ports(&proc.ports, proc_state);
                    if ports.is_empty() {
                        None
                    } else {
                        let joined = ports
                            .iter()
                            .map(|port| port.to_string())
                            .collect::<Vec<_>>()
                            .join("·");
                        Some((format!("Cổng {}", proc.name), joined))
                    }
                })
                .collect();

            let launch_cmds: Vec<(String, String)> = p
                .processes
                .iter()
                .filter(|pr| pr.start_with_project)
                .map(|pr| (pr.name.clone(), pr.command.clone()))
                .collect();
            let launch_cmds = if launch_cmds.is_empty() {
                p.processes
                    .iter()
                    .map(|pr| (pr.name.clone(), pr.command.clone()))
                    .collect()
            } else {
                launch_cmds
            };

            let id_run = p.id.clone();
            let id_restart = p.id.clone();
            let id_web = p.id.clone();
            let id_dir = p.id.clone();
            let st_for_run = st.clone();

            view! {
                <section class="pass">
                    <div class="pass-main">
                        <div class="pass-head">
                            <h1>
                                <span class="dot" style=format!("background:{}", p.color) aria-hidden="true"></span>
                                <span>{p.name}</span>
                            </h1>
                            <span class=format!("pass-st {}", pass_status_icon_class(&worst))>
                                <Icon name=view::status_icon(&worst) />
                                <span>{view::status_label(&worst)}</span>
                            </span>
                            <Show when=move || needs_restart.get()>
                                <span class="pass-note">"chạy lại để áp dụng"</span>
                            </Show>
                            {any_prev_session.then(|| view! {
                                <span class="pass-note">"từ phiên trước, không có log"</span>
                            })}
                        </div>

                        <div class="pass-cells">
                            {port_cells
                                .into_iter()
                                .map(|(label, val)| {
                                    view! {
                                        <div class="pass-cell">
                                            <div class="lb">{label}</div>
                                            <div class="v n">{val}</div>
                                        </div>
                                    }
                                })
                                .collect_view()}
                            <div class="pass-cell">
                                <div class="lb">"Process"</div>
                                <div class="v n">{count_text}</div>
                            </div>
                            <div class="pass-cell">
                                <div class="lb">"Uptime"</div>
                                <div class="v n">{uptime_text}</div>
                            </div>
                            <div class="pass-cell pass-dir">
                                <div class="lb">"Thư mục"</div>
                                <div class="pass-path">{dir_text}</div>
                            </div>
                        </div>
                    </div>

                    <div class="pass-stub">
                        <div class="lb">"Lệnh khởi chạy"</div>
                        <div class="code mono">
                            {launch_cmds
                                .into_iter()
                                .map(|(proc_name, proc_cmd)| {
                                    view! {
                                        <div class="code-line">
                                            <span class="code-proc">{proc_name}</span>
                                            <span class="code-cmd">{proc_cmd}</span>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                        <div class="pass-acts">
                            {if any_active {
                                view! {
                                    <IconButton
                                        icon=IconName::Stop
                                        label="Dừng dự án"
                                        on_click=Callback::new(move |_| {
                                            let id = id_run.clone();
                                            view::act(async move { api::stop_project(&id).await });
                                        })
                                    />
                                }
                                .into_any()
                            } else {
                                view! {
                                    <IconButton
                                        icon=IconName::Play
                                        label="Chạy dự án"
                                        on_click=Callback::new(move |_| {
                                            start_project_with_confirm(id_run.clone(), st_for_run.clone());
                                        })
                                    />
                                }
                                .into_any()
                            }}
                            <IconButton
                                icon=IconName::Restart
                                label="Chạy lại"
                                on_click=Callback::new(move |_| {
                                    let id = id_restart.clone();
                                    view::act(async move { api::restart_project(&id).await });
                                })
                            />
                            <IconButton
                                icon=IconName::Web
                                label="Mở web"
                                primary=true
                                on_click=Callback::new(move |_| {
                                    let id = id_web.clone();
                                    view::act(async move { api::open_web(&id).await });
                                })
                            />
                            <IconButton
                                icon=IconName::Folder
                                label="Mở thư mục"
                                on_click=Callback::new(move |_| {
                                    let id = id_dir.clone();
                                    view::act(async move { api::open_folder(&id).await });
                                })
                            />
                            <IconButton
                                icon=IconName::Edit
                                label="Sửa dự án"
                                on_click=on_edit
                            />
                        </div>
                    </div>
                </section>
            }
            .into_any()
        }}
    }
}
