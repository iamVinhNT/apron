//! Add / edit / delete a project: folder picker, scripts from `package.json`,
//! process rows (name, command, cwd, ports, env, start-with-project), errors at
//! each field, duplicate-port warning, "chạy lại để áp dụng", guarded delete.
//!
//! Owner: T9.

use crate::api;
use crate::icons::{Icon, IconButton, IconName};
use crate::view;
use apron_shared::{FieldError, Process, Project, ScriptEntry};
use leptos::prelude::*;
use std::collections::{BTreeMap, HashSet};
use wasm_bindgen::JsCast;

const COLOR_PRESETS: &[(&str, &str)] = &[
    ("#7aa2f7", "Xanh dương"),
    ("#73daca", "Ngọc lam"),
    ("#bb9af7", "Tím"),
    ("#7dd99a", "Xanh lá"),
    ("#ff8a80", "San hô"),
    ("#e0af68", "Vàng cát"),
    ("#f7768e", "Hồng"),
    ("#9ece6a", "Lục nhạt"),
];

#[cfg(target_arch = "wasm32")]
mod dom {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(inline_js = "
        export function active_el() {
            return document.activeElement || null;
        }
        export function focus_el(el) {
            if (el && typeof el.focus === 'function') {
                el.focus();
            }
        }
        export function trap_tab(container, shift) {
            if (!container) return false;
            const sel = 'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex=\"-1\"])';
            const list = Array.from(container.querySelectorAll(sel)).filter(el => el.offsetParent !== null);
            if (list.length === 0) return false;
            const first = list[0];
            const last = list[list.length - 1];
            const cur = document.activeElement;
            if (shift) {
                if (cur === first || !container.contains(cur)) {
                    last.focus();
                    return true;
                }
            } else {
                if (cur === last || !container.contains(cur)) {
                    first.focus();
                    return true;
                }
            }
            return false;
        }
    ")]
    extern "C" {
        pub fn active_el() -> Option<web_sys::HtmlElement>;
        pub fn focus_el(el: &web_sys::HtmlElement);
        pub fn trap_tab(container: &web_sys::Element, shift: bool) -> bool;
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod dom {
    pub fn active_el() -> Option<web_sys::HtmlElement> {
        None
    }
    pub fn focus_el(_el: &web_sys::HtmlElement) {}
    pub fn trap_tab(_container: &web_sys::Element, _shift: bool) -> bool {
        false
    }
}

#[derive(Clone)]
struct ProcessDraft {
    uid: usize,
    id: String,
    name: RwSignal<String>,
    command: RwSignal<String>,
    cwd: RwSignal<String>,
    ports: RwSignal<String>,
    env: RwSignal<String>,
    start_with_project: RwSignal<bool>,
}

impl ProcessDraft {
    fn from_process(uid: usize, proc: &Process) -> Self {
        Self {
            uid,
            id: proc.id.clone(),
            name: RwSignal::new(proc.name.clone()),
            command: RwSignal::new(proc.command.clone()),
            cwd: RwSignal::new(proc.cwd.clone().unwrap_or_default()),
            ports: RwSignal::new(format_ports(&proc.ports)),
            env: RwSignal::new(format_env(&proc.env)),
            start_with_project: RwSignal::new(proc.start_with_project),
        }
    }

    fn empty(uid: usize) -> Self {
        Self {
            uid,
            id: String::new(),
            name: RwSignal::new(String::new()),
            command: RwSignal::new(String::new()),
            cwd: RwSignal::new(String::new()),
            ports: RwSignal::new(String::new()),
            env: RwSignal::new(String::new()),
            start_with_project: RwSignal::new(true),
        }
    }

    fn to_input(&self) -> ProcessInput {
        ProcessInput {
            id: self.id.clone(),
            name: self.name.get_untracked(),
            command: self.command.get_untracked(),
            cwd: self.cwd.get_untracked(),
            ports: self.ports.get_untracked(),
            env: self.env.get_untracked(),
            start_with_project: self.start_with_project.get_untracked(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProcessInput {
    id: String,
    name: String,
    command: String,
    cwd: String,
    ports: String,
    env: String,
    start_with_project: bool,
}

fn format_ports(ports: &[u16]) -> String {
    ports
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse_ports(raw: &str) -> Result<Vec<u16>, String> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let port = trimmed
            .parse::<u16>()
            .map_err(|_| "Cổng phải nằm trong khoảng 1–65535".to_string())?;
        if port == 0 {
            return Err("Cổng phải nằm trong khoảng 1–65535".to_string());
        }
        out.push(port);
    }
    Ok(out)
}

fn format_env(env: &BTreeMap<String, String>) -> String {
    env.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_env(raw: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err("Mỗi dòng phải có dạng KEY=VALUE".to_string());
        };
        let key = k.trim();
        if key.is_empty() {
            return Err("Tên biến môi trường không được để trống".to_string());
        }
        out.insert(key.to_string(), v.trim().to_string());
    }
    Ok(out)
}

fn duplicate_port_warnings(ports: &[u16], others: &[Project]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut warnings = Vec::new();
    for &port in ports {
        for other in others {
            if other.processes.iter().any(|op| op.ports.contains(&port))
                && seen.insert((port, other.id.clone()))
            {
                warnings.push(format!(
                    "Cổng {port} cũng đang được khai báo ở dự án {}",
                    other.name
                ));
            }
        }
    }
    warnings
}

fn validate_and_build(
    id: &str,
    name: &str,
    root_dir: &str,
    color: &str,
    web_url: &str,
    processes: &[ProcessInput],
    others: &[Project],
) -> Result<Project, Vec<FieldError>> {
    let mut errors = Vec::new();

    if root_dir.trim().is_empty() {
        errors.push(FieldError {
            field: "root_dir".into(),
            message: "Vui lòng chọn thư mục dự án".into(),
        });
    }

    let name_norm = name.trim().to_lowercase();
    if name_norm.is_empty() {
        errors.push(FieldError {
            field: "name".into(),
            message: "Tên dự án không được để trống".into(),
        });
    } else if others
        .iter()
        .any(|o| o.name.trim().to_lowercase() == name_norm)
    {
        errors.push(FieldError {
            field: "name".into(),
            message: "Tên dự án đã tồn tại".into(),
        });
    }

    if processes.is_empty() {
        errors.push(FieldError {
            field: "processes".into(),
            message: "Dự án phải có ít nhất một process".into(),
        });
    }

    let mut seen_proc_names = HashSet::new();
    let mut built_procs = Vec::with_capacity(processes.len());

    for (i, proc) in processes.iter().enumerate() {
        let proc_name_norm = proc.name.trim().to_lowercase();
        if proc_name_norm.is_empty() {
            errors.push(FieldError {
                field: format!("processes[{i}].name"),
                message: "Tên process không được để trống".into(),
            });
        } else if !seen_proc_names.insert(proc_name_norm) {
            errors.push(FieldError {
                field: format!("processes[{i}].name"),
                message: "Tên process bị trùng trong dự án".into(),
            });
        }

        if proc.command.trim().is_empty() {
            errors.push(FieldError {
                field: format!("processes[{i}].command"),
                message: "Lệnh không được để trống".into(),
            });
        }

        let ports = match parse_ports(&proc.ports) {
            Ok(p) => p,
            Err(msg) => {
                errors.push(FieldError {
                    field: format!("processes[{i}].ports"),
                    message: msg,
                });
                Vec::new()
            }
        };

        let env = match parse_env(&proc.env) {
            Ok(e) => e,
            Err(msg) => {
                errors.push(FieldError {
                    field: format!("processes[{i}].env"),
                    message: msg,
                });
                BTreeMap::new()
            }
        };

        let cwd = proc.cwd.trim();
        built_procs.push(Process {
            id: proc.id.clone(),
            name: proc.name.trim().to_string(),
            command: proc.command.trim().to_string(),
            cwd: if cwd.is_empty() {
                None
            } else {
                Some(cwd.to_string())
            },
            ports,
            env,
            start_with_project: proc.start_with_project,
        });
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let web_trimmed = web_url.trim();
    Ok(Project {
        id: id.to_string(),
        name: name.trim().to_string(),
        root_dir: root_dir.trim().to_string(),
        color: color.to_string(),
        web_url: if web_trimmed.is_empty() {
            None
        } else {
            Some(web_trimmed.to_string())
        },
        processes: built_procs,
    })
}

fn find_error(errors: &[FieldError], field: &str) -> Option<String> {
    errors
        .iter()
        .find(|e| e.field == field)
        .map(|e| e.message.clone())
}

fn process_field_error(
    errors: &[FieldError],
    uids: &[usize],
    uid: usize,
    suffix: &str,
) -> Option<String> {
    let idx = uids.iter().position(|&u| u == uid)?;
    let key = format!("processes[{idx}].{suffix}");
    find_error(errors, &key)
}

/// `initial = None` adds a project. `others` are the other projects (for
/// duplicate checks shown before saving). `running` blocks delete.
#[component]
pub fn ProjectForm(
    initial: Option<Project>,
    others: Vec<Project>,
    running: bool,
    on_close: Callback<()>,
) -> impl IntoView {
    let is_edit = initial.is_some();
    let title = if is_edit {
        "Sửa dự án"
    } else {
        "Thêm dự án"
    };

    let project_id = initial.as_ref().map(|p| p.id.clone()).unwrap_or_default();
    let name = RwSignal::new(initial.as_ref().map(|p| p.name.clone()).unwrap_or_default());
    let root_dir = RwSignal::new(
        initial
            .as_ref()
            .map(|p| p.root_dir.clone())
            .unwrap_or_default(),
    );
    let color = RwSignal::new(
        initial
            .as_ref()
            .map(|p| p.color.clone())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| COLOR_PRESETS[0].0.to_string()),
    );
    let web_url = RwSignal::new(
        initial
            .as_ref()
            .and_then(|p| p.web_url.clone())
            .unwrap_or_default(),
    );

    let next_uid = RwSignal::new(0usize);
    let initial_procs: Vec<ProcessDraft> = match &initial {
        Some(p) => p
            .processes
            .iter()
            .enumerate()
            .map(|(idx, proc)| ProcessDraft::from_process(idx, proc))
            .collect(),
        None => Vec::new(),
    };
    next_uid.set(initial_procs.len());
    let processes = RwSignal::new(initial_procs);

    let scripts = RwSignal::new(Vec::<ScriptEntry>::new());
    let field_errors = RwSignal::new(Vec::<FieldError>::new());
    let save_warnings = RwSignal::new(Vec::<String>::new());
    let top_error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);

    let others = StoredValue::new(others);
    let prev_focus = StoredValue::new_local(dom::active_el());
    let dialog_ref = NodeRef::<leptos::html::Div>::new();
    let name_input_ref = NodeRef::<leptos::html::Input>::new();

    let restore_focus = move || {
        if let Some(el) = prev_focus.with_value(|v| v.clone()) {
            dom::focus_el(&el);
        }
    };

    on_cleanup(move || {
        restore_focus();
    });

    Effect::new(move |_| {
        if let Some(input) = name_input_ref.get() {
            let el: &web_sys::HtmlElement = input.as_ref();
            dom::focus_el(el);
        }
    });

    let close = move || {
        on_close.run(());
    };

    let on_keydown = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            close();
            return;
        }
        if ev.key() == "Tab"
            && let Some(dialog) = dialog_ref.get()
        {
            let el: &web_sys::Element = dialog.as_ref();
            if dom::trap_tab(el, ev.shift_key()) {
                ev.prevent_default();
            }
        }
    };

    let on_pick_folder = move |_| {
        if busy.get_untracked() {
            return;
        }
        top_error.set(None);
        leptos::task::spawn_local(async move {
            match api::pick_folder().await {
                Ok(Some(dir)) => {
                    root_dir.set(dir.clone());
                    if !is_edit {
                        match api::list_scripts(&dir).await {
                            Ok(list) => scripts.set(list),
                            Err(e) => {
                                scripts.set(Vec::new());
                                top_error.set(Some(e));
                            }
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => top_error.set(Some(e)),
            }
        });
    };

    let add_process_row = move |_| {
        let uid = next_uid.get_untracked();
        next_uid.set(uid + 1);
        processes.update(|list| list.push(ProcessDraft::empty(uid)));
    };

    let on_submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        top_error.set(None);
        save_warnings.set(Vec::new());

        let inputs: Vec<ProcessInput> =
            processes.with_untracked(|list| list.iter().map(ProcessDraft::to_input).collect());
        let built = others.with_value(|o| {
            validate_and_build(
                &project_id,
                &name.get_untracked(),
                &root_dir.get_untracked(),
                &color.get_untracked(),
                &web_url.get_untracked(),
                &inputs,
                o,
            )
        });

        let project = match built {
            Ok(p) => {
                field_errors.set(Vec::new());
                p
            }
            Err(errs) => {
                field_errors.set(errs);
                return;
            }
        };

        busy.set(true);
        leptos::task::spawn_local(async move {
            let res = api::save_project(&project).await;
            busy.set(false);
            match res {
                Ok(save_res) => {
                    if save_res.errors.is_empty() {
                        close();
                    } else {
                        field_errors.set(save_res.errors);
                        save_warnings.set(save_res.warnings);
                    }
                }
                Err(e) => top_error.set(Some(e)),
            }
        });
    };

    let delete_id = initial.as_ref().map(|p| p.id.clone()).unwrap_or_default();
    let on_delete = move |_| {
        if running || busy.get_untracked() || delete_id.is_empty() {
            return;
        }
        let proj_name = name.get_untracked();
        let msg = format!("Xóa dự án {proj_name}? Thao tác này không hoàn tác được.");
        if !view::confirm(&msg) {
            return;
        }
        let id = delete_id.clone();
        top_error.set(None);
        busy.set(true);
        leptos::task::spawn_local(async move {
            let res = api::delete_project(&id).await;
            busy.set(false);
            match res {
                Ok(()) => close(),
                Err(e) => top_error.set(Some(e)),
            }
        });
    };

    let each_procs = move || processes.get();
    let backdrop_down = StoredValue::new(false);

    view! {
        <div
            class="form-backdrop"
            on:keydown=on_keydown
            on:mousedown=move |ev| {
                backdrop_down.set_value(ev.target() == ev.current_target());
            }
            on:click=move |ev| {
                let down_on_backdrop = backdrop_down.get_value();
                backdrop_down.set_value(false);
                if down_on_backdrop && ev.target() == ev.current_target() {
                    close();
                }
            }
        >
            <div
                class="form-dialog"
                node_ref=dialog_ref
                role="dialog"
                aria-modal="true"
                aria-labelledby="project-form-title"
                tabindex="-1"
            >
                <div class="form-head">
                    <h2 id="project-form-title">{title}</h2>
                    <IconButton
                        icon=IconName::Close
                        label="Đóng"
                        on_click=Callback::new(move |_| close())
                    />
                </div>

                <form class="form-form" on:submit=on_submit novalidate>
                    <div class="form-body">
                    <Show when=move || top_error.get().is_some()>
                        <div class="form-alert" role="alert">
                            <Icon name=IconName::Error />
                            <span>{move || top_error.get().unwrap_or_default()}</span>
                        </div>
                    </Show>

                    <div class="field">
                        <label for="pf-name">"Tên dự án"</label>
                        <input
                            id="pf-name"
                            type="text"
                            node_ref=name_input_ref
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev))
                            aria-invalid=move || find_error(&field_errors.get(), "name").is_some().to_string()
                            aria-describedby=move || find_error(&field_errors.get(), "name").map(|_| "err-name")
                        />
                        {move || find_error(&field_errors.get(), "name").map(|msg| view! {
                            <p id="err-name" class="field-err">{msg}</p>
                        })}
                    </div>

                    <div class="field">
                        <label for="pf-root">"Thư mục"</label>
                        <div class="folder-row">
                            <input
                                id="pf-root"
                                type="text"
                                class="mono"
                                readonly
                                placeholder="Chưa chọn thư mục"
                                prop:value=move || root_dir.get()
                                aria-invalid=move || find_error(&field_errors.get(), "root_dir").is_some().to_string()
                                aria-describedby=move || find_error(&field_errors.get(), "root_dir").map(|_| "err-root")
                            />
                            <button
                                type="button"
                                class="btn"
                                disabled=move || busy.get()
                                on:click=on_pick_folder
                            >
                                <Icon name=IconName::Folder />
                                <span>"Chọn thư mục"</span>
                            </button>
                        </div>
                        {move || find_error(&field_errors.get(), "root_dir").map(|msg| view! {
                            <p id="err-root" class="field-err">{msg}</p>
                        })}
                    </div>

                    <Show when=move || !is_edit && !scripts.with(Vec::is_empty)>
                        <fieldset class="scripts-box">
                            <legend class="lb">"Script từ package.json"</legend>
                            <div class="scripts-list">
                                {move || scripts.get().into_iter().map(|s| {
                                    let s_name = s.name.clone();
                                    let s_cmd = s.command.clone();
                                    let s_body = s.body.clone();
                                    let s_name_chk = s_name.clone();
                                    let checked = move || {
                                        processes.with(|list| {
                                            list.iter().any(|p| p.name.get() == s_name_chk)
                                        })
                                    };
                                    let on_toggle = move |ev: web_sys::Event| {
                                        let target = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok());
                                        let is_checked = target.map(|el| el.checked()).unwrap_or(false);
                                        if is_checked {
                                            let uid = next_uid.get_untracked();
                                            next_uid.set(uid + 1);
                                            let draft = ProcessDraft::empty(uid);
                                            draft.name.set(s_name.clone());
                                            draft.command.set(s_cmd.clone());
                                            processes.update(|list| list.push(draft));
                                        } else {
                                            processes.update(|list| {
                                                list.retain(|p| p.name.get_untracked() != s_name);
                                            });
                                        }
                                    };
                                    let label_text = format!("{} — {}", s.name, s_body);
                                    view! {
                                        <label class="script-item">
                                            <input
                                                type="checkbox"
                                                prop:checked=checked
                                                on:change=on_toggle
                                            />
                                            <span class="mono">{label_text}</span>
                                        </label>
                                    }
                                }).collect_view()}
                            </div>
                        </fieldset>
                    </Show>

                    <div class="field-row">
                        <div class="field">
                            <span id="pf-color-label" class="field-label">"Màu nhận diện"</span>
                            <div class="swatches" role="radiogroup" aria-labelledby="pf-color-label">
                                {COLOR_PRESETS.iter().map(|&(hex, label)| {
                                    let is_selected = move || color.get().eq_ignore_ascii_case(hex);
                                    view! {
                                        <button
                                            type="button"
                                            role="radio"
                                            class=move || if is_selected() { "swatch sel" } else { "swatch" }
                                            aria-checked=move || is_selected().to_string()
                                            aria-label=label
                                            title=label
                                            on:click=move |_| color.set(hex.to_string())
                                        >
                                            <span class="swatch-dot" style=format!("background:{hex}") aria-hidden="true"></span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        <div class="field field-grow">
                            <label for="pf-web">"URL web (tùy chọn)"</label>
                            <input
                                id="pf-web"
                                type="url"
                                class="mono"
                                placeholder="http://localhost:5173"
                                prop:value=move || web_url.get()
                                on:input=move |ev| web_url.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    <div class="proc-section">
                        <div class="proc-head">
                            <span class="field-label">"Processes"</span>
                            <button type="button" class="btn" on:click=add_process_row>
                                <Icon name=IconName::Add />
                                <span>"Thêm process"</span>
                            </button>
                        </div>
                        {move || find_error(&field_errors.get(), "processes").map(|msg| view! {
                            <p class="field-err" role="alert">{msg}</p>
                        })}

                        <div class="proc-list">
                            <For
                                each=each_procs
                                key=|row| row.uid
                                children=move |row| {
                                    let uid = row.uid;
                                    let name_sig = row.name;
                                    let cmd_sig = row.command;
                                    let cwd_sig = row.cwd;
                                    let ports_sig = row.ports;
                                    let env_sig = row.env;
                                    let swp_sig = row.start_with_project;

                                    let name_id = format!("proc-{uid}-name");
                                    let cmd_id = format!("proc-{uid}-cmd");
                                    let cwd_id = format!("proc-{uid}-cwd");
                                    let ports_id = format!("proc-{uid}-ports");
                                    let env_id = format!("proc-{uid}-env");
                                    let swp_id = format!("proc-{uid}-swp");

                                    let name_err_id = format!("err-proc-{uid}-name");
                                    let cmd_err_id = format!("err-proc-{uid}-cmd");
                                    let ports_err_id = format!("err-proc-{uid}-ports");
                                    let env_err_id = format!("err-proc-{uid}-env");

                                    let err_for = move |suffix: &'static str| {
                                        let errs = field_errors.get();
                                        processes.with(|list| {
                                            let uids: Vec<usize> =
                                                list.iter().map(|r| r.uid).collect();
                                            process_field_error(&errs, &uids, uid, suffix)
                                        })
                                    };

                                    let port_warnings = move || {
                                        let raw = ports_sig.get();
                                        let Ok(parsed) = parse_ports(&raw) else {
                                            return Vec::new();
                                        };
                                        others.with_value(|o| duplicate_port_warnings(&parsed, o))
                                    };

                                    view! {
                                        <div class="proc-row">
                                            <div class="proc-grid">
                                                <div class="field">
                                                    <label for=name_id.clone()>"Tên process"</label>
                                                    <input
                                                        id=name_id
                                                        type="text"
                                                        prop:value=move || name_sig.get()
                                                        on:input=move |ev| name_sig.set(event_target_value(&ev))
                                                        aria-invalid=move || err_for("name").is_some().to_string()
                                                        aria-describedby=move || err_for("name").map(|_| name_err_id.clone())
                                                    />
                                                    {move || err_for("name").map(|msg| view! {
                                                        <p id=format!("err-proc-{uid}-name") class="field-err">{msg}</p>
                                                    })}
                                                </div>

                                                <div class="field">
                                                    <label for=cmd_id.clone()>"Lệnh"</label>
                                                    <input
                                                        id=cmd_id
                                                        type="text"
                                                        class="mono"
                                                        prop:value=move || cmd_sig.get()
                                                        on:input=move |ev| cmd_sig.set(event_target_value(&ev))
                                                        aria-invalid=move || err_for("command").is_some().to_string()
                                                        aria-describedby=move || err_for("command").map(|_| cmd_err_id.clone())
                                                    />
                                                    {move || err_for("command").map(|msg| view! {
                                                        <p id=format!("err-proc-{uid}-cmd") class="field-err">{msg}</p>
                                                    })}
                                                </div>

                                                <div class="field">
                                                    <label for=cwd_id.clone()>"Thư mục làm việc (tùy chọn)"</label>
                                                    <input
                                                        id=cwd_id
                                                        type="text"
                                                        class="mono"
                                                        prop:value=move || cwd_sig.get()
                                                        on:input=move |ev| cwd_sig.set(event_target_value(&ev))
                                                    />
                                                </div>

                                                <div class="field">
                                                    <label for=ports_id.clone()>"Cổng (phân cách dấu phẩy)"</label>
                                                    <input
                                                        id=ports_id
                                                        type="text"
                                                        class="mono n"
                                                        placeholder="4000, 5173"
                                                        prop:value=move || ports_sig.get()
                                                        on:input=move |ev| ports_sig.set(event_target_value(&ev))
                                                        aria-invalid=move || err_for("ports").is_some().to_string()
                                                        aria-describedby=move || err_for("ports").map(|_| ports_err_id.clone())
                                                    />
                                                    {move || err_for("ports").map(|msg| view! {
                                                        <p id=format!("err-proc-{uid}-ports") class="field-err">{msg}</p>
                                                    })}
                                                    {move || port_warnings().into_iter().map(|w| view! {
                                                        <p class="field-warn">
                                                            <Icon name=IconName::Warn />
                                                            <span>{w}</span>
                                                        </p>
                                                    }).collect_view()}
                                                </div>
                                            </div>

                                            <div class="field">
                                                <label for=env_id.clone()>"Biến môi trường (KEY=VALUE mỗi dòng)"</label>
                                                <textarea
                                                    id=env_id
                                                    rows="2"
                                                    class="mono"
                                                    placeholder="PORT=4000"
                                                    prop:value=move || env_sig.get()
                                                    on:input=move |ev| env_sig.set(event_target_value(&ev))
                                                    aria-invalid=move || err_for("env").is_some().to_string()
                                                    aria-describedby=move || err_for("env").map(|_| env_err_id.clone())
                                                />
                                                {move || err_for("env").map(|msg| view! {
                                                    <p id=format!("err-proc-{uid}-env") class="field-err">{msg}</p>
                                                })}
                                            </div>

                                            <div class="proc-foot">
                                                <label class="chk" for=swp_id.clone()>
                                                    <input
                                                        id=swp_id.clone()
                                                        type="checkbox"
                                                        prop:checked=move || swp_sig.get()
                                                        on:change=move |ev| swp_sig.set(event_target_checked(&ev))
                                                    />
                                                    <span>"Chạy cùng dự án"</span>
                                                </label>
                                                <IconButton
                                                    icon=IconName::Delete
                                                    label="Xóa process"
                                                    on_click=Callback::new(move |_| {
                                                        processes.update(|list| list.retain(|p| p.uid != uid));
                                                    })
                                                />
                                            </div>
                                        </div>
                                    }
                                }
                            />
                        </div>
                    </div>

                    <Show when=move || !save_warnings.with(Vec::is_empty)>
                        <div class="form-warnings">
                            {move || save_warnings.get().into_iter().map(|w| view! {
                                <p class="field-warn">
                                    <Icon name=IconName::Warn />
                                    <span>{w}</span>
                                </p>
                            }).collect_view()}
                        </div>
                    </Show>

                    </div>

                    <div class="form-foot">
                        <Show when=move || is_edit && running>
                            <p class="form-running-note">
                                "Dự án đang chạy: thay đổi áp dụng ở lần chạy lại kế tiếp"
                            </p>
                        </Show>
                        <div class="form-actions">
                            {if is_edit {
                                view! {
                                    <button
                                        type="button"
                                        class="btn btn-danger"
                                        disabled=move || running || busy.get()
                                        title=if running { "Dừng dự án trước khi xóa" } else { "Xóa dự án" }
                                        on:click=on_delete
                                    >
                                        <Icon name=IconName::Delete />
                                        <span>"Xóa dự án"</span>
                                    </button>
                                }
                                .into_any()
                            } else {
                                view! { <span></span> }.into_any()
                            }}
                            <div class="form-actions-right">
                                <button
                                    type="button"
                                    class="btn"
                                    disabled=move || busy.get()
                                    on:click=move |_| close()
                                >
                                    "Hủy"
                                </button>
                                <button
                                    type="submit"
                                    class="btn btn-primary"
                                    disabled=move || busy.get()
                                >
                                    "Lưu"
                                </button>
                            </div>
                        </div>
                    </div>
                </form>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_other(id: &str, name: &str, ports: Vec<u16>) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
            root_dir: format!("/tmp/{name}"),
            color: "#7aa2f7".into(),
            web_url: None,
            processes: vec![Process {
                id: "dev".into(),
                name: "dev".into(),
                command: "npm run dev".into(),
                cwd: None,
                ports,
                env: BTreeMap::new(),
                start_with_project: true,
            }],
        }
    }

    fn valid_proc_input() -> ProcessInput {
        ProcessInput {
            id: String::new(),
            name: "dev".into(),
            command: "npm run dev".into(),
            cwd: String::new(),
            ports: "3000, 5173".into(),
            env: "NODE_ENV=development".into(),
            start_with_project: true,
        }
    }

    #[test]
    fn parse_ports_valid_and_invalid() {
        assert_eq!(parse_ports("").unwrap(), Vec::<u16>::new());
        assert_eq!(parse_ports(" 4000 , 5173 ").unwrap(), vec![4000, 5173]);
        assert!(parse_ports("0").is_err());
        assert!(parse_ports("70000").is_err());
        assert!(parse_ports("abc").is_err());
    }

    #[test]
    fn parse_env_valid_and_invalid() {
        let env = parse_env("A=1\n\nB=hello=world\n").unwrap();
        assert_eq!(env.get("A").map(String::as_str), Some("1"));
        assert_eq!(env.get("B").map(String::as_str), Some("hello=world"));
        assert!(parse_env("NO_EQUALS").is_err());
        assert!(parse_env("=missing_key").is_err());
    }

    #[test]
    fn duplicate_port_warnings_detects_other_projects() {
        let others = vec![sample_other("kube", "kube-dojo", vec![4000, 5173])];
        let warnings = duplicate_port_warnings(&[5173, 4310], &others);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("5173"));
        assert!(warnings[0].contains("kube-dojo"));
    }

    #[test]
    fn validate_and_build_checks_required_fields_and_duplicates() {
        let others = vec![sample_other("kube", "kube-dojo", vec![5173])];
        let errs =
            validate_and_build("", " KUBE-DOJO ", "", "#7aa2f7", "", &[], &others).unwrap_err();
        assert!(find_error(&errs, "root_dir").is_some());
        assert!(find_error(&errs, "name").is_some());
        assert!(find_error(&errs, "processes").is_some());
    }

    #[test]
    fn validate_and_build_checks_process_fields() {
        let mut bad = valid_proc_input();
        bad.name = " ".into();
        bad.command = "".into();
        bad.ports = "bad".into();
        bad.env = "broken".into();

        let errs =
            validate_and_build("", "demo", "/tmp/demo", "#7aa2f7", "", &[bad], &[]).unwrap_err();
        assert!(find_error(&errs, "processes[0].name").is_some());
        assert!(find_error(&errs, "processes[0].command").is_some());
        assert!(find_error(&errs, "processes[0].ports").is_some());
        assert!(find_error(&errs, "processes[0].env").is_some());
    }

    #[test]
    fn validate_and_build_succeeds_for_valid_project() {
        let proj = validate_and_build(
            "",
            "demo",
            "/tmp/demo",
            "#7aa2f7",
            "http://localhost:5173",
            &[valid_proc_input()],
            &[],
        )
        .unwrap();
        assert_eq!(proj.id, "");
        assert_eq!(proj.processes[0].id, "");
        assert_eq!(proj.processes[0].ports, vec![3000, 5173]);
        assert_eq!(proj.web_url.as_deref(), Some("http://localhost:5173"));
    }

    #[test]
    fn process_field_error_tracks_uid_after_removal() {
        // Suppose uids were [0 (dev), 1 (build), 2 (test)], then uid 0 was removed -> [1, 2].
        let uids = [1, 2];
        let errors = vec![
            FieldError {
                field: "processes[0].ports".into(),
                message: "bad port".into(),
            },
            FieldError {
                field: "processes[1].command".into(),
                message: "missing command".into(),
            },
        ];
        assert_eq!(
            process_field_error(&errors, &uids, 1, "ports").as_deref(),
            Some("bad port")
        );
        assert_eq!(
            process_field_error(&errors, &uids, 2, "command").as_deref(),
            Some("missing command")
        );
        assert_eq!(process_field_error(&errors, &uids, 0, "ports"), None);
    }
}
