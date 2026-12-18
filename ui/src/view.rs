//! Small view helpers every component uses: status words and icons, time
//! formatting, running an API call with error reporting.
//!
//! Contract file: only the lead changes it.

use crate::icons::IconName;
use apron_shared::{ProcessState, ProcessStatus, Project};
use leptos::prelude::*;
use std::future::Future;

/// Last error from an action, shown by `app.rs`. Provided as context there.
#[derive(Clone, Copy)]
pub struct ErrorSink(pub RwSignal<Option<String>>);

/// Runs an API call in the background; an `Err` goes to the [`ErrorSink`] context.
pub fn act(fut: impl Future<Output = Result<(), String>> + 'static) {
    let sink = use_context::<ErrorSink>();
    leptos::task::spawn_local(async move {
        if let Err(e) = fut.await
            && let Some(ErrorSink(err)) = sink
        {
            err.set(Some(e));
        }
    });
}

/// Native confirm dialog. ponytail: uses `window.confirm`; replace with an
/// in-app dialog if WebKitGTK's native one looks out of place.
pub fn confirm(message: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.confirm_with_message(message).ok())
        .unwrap_or(false)
}

/// The word shown next to the status icon.
pub fn status_label(status: &ProcessStatus) -> String {
    match status {
        ProcessStatus::Stopped => "Đã dừng".into(),
        ProcessStatus::Starting => "Đang khởi động".into(),
        ProcessStatus::Running => "Đang chạy".into(),
        ProcessStatus::Done => "Hoàn tất".into(),
        ProcessStatus::Failed { code: Some(c) } => format!("Lỗi (mã {c})"),
        ProcessStatus::Failed { code: None } => "Lỗi".into(),
        ProcessStatus::PortBusy { port, pid, name } => {
            format!("Cổng {port} bị chiếm: {name} (PID {pid})")
        }
    }
}

pub fn status_icon(status: &ProcessStatus) -> IconName {
    match status {
        ProcessStatus::Stopped | ProcessStatus::Done => IconName::Stopped,
        ProcessStatus::Starting | ProcessStatus::Running => IconName::Running,
        ProcessStatus::Failed { .. } => IconName::Error,
        ProcessStatus::PortBusy { .. } => IconName::Warn,
    }
}

/// CSS class for the status colour: `st-run`, `st-stop`, `st-err`, `st-warn`.
pub fn status_class(status: &ProcessStatus) -> &'static str {
    match status {
        ProcessStatus::Starting | ProcessStatus::Running => "st-run",
        ProcessStatus::Stopped | ProcessStatus::Done => "st-stop",
        ProcessStatus::Failed { .. } => "st-err",
        ProcessStatus::PortBusy { .. } => "st-warn",
    }
}

pub fn is_active(status: &ProcessStatus) -> bool {
    matches!(status, ProcessStatus::Starting | ProcessStatus::Running)
}

/// States of one project's processes, in the project's process order.
pub fn states_of<'a>(project: &Project, all: &'a [ProcessState]) -> Vec<&'a ProcessState> {
    project
        .processes
        .iter()
        .filter_map(|p| {
            all.iter()
                .find(|s| s.project_id == project.id && s.process_id == p.id)
        })
        .collect()
}

/// "1/2": active processes over all processes.
pub fn running_count(project: &Project, all: &[ProcessState]) -> String {
    let active = states_of(project, all)
        .iter()
        .filter(|s| is_active(&s.status))
        .count();
    format!("{active}/{}", project.processes.len())
}

/// The project row lights `#ffb000` while any of its processes is unseen.
pub fn project_unseen(project: &Project, all: &[ProcessState]) -> bool {
    states_of(project, all).iter().any(|s| s.unseen)
}

/// Ports to show for a process: declared ones, else those caught from the log.
pub fn shown_ports(declared: &[u16], state: Option<&ProcessState>) -> Vec<u16> {
    if declared.is_empty() {
        state.map(|s| s.detected_ports.clone()).unwrap_or_default()
    } else {
        declared.to_vec()
    }
}

pub fn now_ms() -> u64 {
    js_sys::Date::now() as u64
}

/// "42:10" or "1:02:03" for an uptime.
pub fn fmt_uptime(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Local wall-clock "08:36:21" for a Unix time in milliseconds.
pub fn fmt_clock(ms: u64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64));
    format!(
        "{:02}:{:02}:{:02}",
        d.get_hours(),
        d.get_minutes(),
        d.get_seconds()
    )
}

/// `~/DEV/x` for `/home/me/DEV/x`.
pub fn short_path(path: &str, home: Option<&str>) -> String {
    match home {
        Some(h) if !h.is_empty() && path.starts_with(h) => format!("~{}", &path[h.len()..]),
        _ => path.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_formats() {
        assert_eq!(fmt_uptime(2_530_000), "42:10");
        assert_eq!(fmt_uptime(3_723_000), "1:02:03");
    }

    #[test]
    fn short_path_replaces_home() {
        assert_eq!(short_path("/home/me/DEV/a", Some("/home/me")), "~/DEV/a");
        assert_eq!(short_path("/srv/a", Some("/home/me")), "/srv/a");
    }
}
