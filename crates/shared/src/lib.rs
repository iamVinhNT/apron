//! Types shared by the Tauri backend (`apron`) and the Leptos UI (`apron-ui`).
//!
//! This file is the contract between workers. Only the lead changes it.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Event the backend emits with a full [`Snapshot`] whenever any state changes.
pub const STATE_EVENT: &str = "apron://state";

/// Lines kept per process in the log ring buffer.
pub const MAX_LOG_LINES: usize = 5000;

/// One project in `~/.config/apron/projects.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root_dir: String,
    /// Small identity dot next to the name, e.g. `#7aa2f7`. Not an accent colour.
    pub color: String,
    #[serde(default)]
    pub web_url: Option<String>,
    pub processes: Vec<Process>,
}

/// One long-running or one-shot command inside a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pub id: String,
    pub name: String,
    pub command: String,
    /// Working directory; `None` means the project's `root_dir`.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Declared ports; empty means the port is detected from the log.
    #[serde(default)]
    pub ports: Vec<u16>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default = "default_true")]
    pub start_with_project: bool,
}

fn default_true() -> bool {
    true
}

/// Status of one process, as shown in the UI (always with an icon and a word).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProcessStatus {
    /// Đã dừng
    Stopped,
    /// Đang khởi động
    Starting,
    /// Đang chạy
    Running,
    /// Hoàn tất: exited with code 0.
    Done,
    /// Lỗi: exited non-zero (or by a signal) without the user asking.
    Failed { code: Option<i32> },
    /// Cổng bị chiếm: a declared port of a stopped process is held by an outside process.
    PortBusy { port: u16, pid: u32, name: String },
}

/// Live state of one process, keyed by `(project_id, process_id)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessState {
    pub project_id: String,
    pub process_id: String,
    pub status: ProcessStatus,
    /// Process group id (equal to the leader's pid) while it runs.
    pub pid: Option<u32>,
    /// Unix time in milliseconds when the current run started.
    pub started_at: Option<u64>,
    /// Ports caught from the log when the process declares none.
    pub detected_ports: Vec<u16>,
    /// Re-adopted from `state.json` after Apron was killed: no log is available.
    pub from_previous_session: bool,
    /// Status changed and the user has not opened this project since: render with `#ffb000`.
    pub unseen: bool,
}

/// Everything the UI renders. Sent by `get_snapshot` and with every [`STATE_EVENT`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub projects: Vec<Project>,
    pub processes: Vec<ProcessState>,
    /// Set when `projects.json` could not be read; holds a message with the file path.
    pub config_error: Option<String>,
    /// Ids of projects edited while running: show "chạy lại để áp dụng".
    pub needs_restart: Vec<String>,
    /// False when no tray icon could be created (closing the window then quits).
    pub tray_available: bool,
    /// The user's home directory, so the UI can show `~/DEV/x`.
    pub home: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stream {
    Stdout,
    Stderr,
    /// Lines Apron writes itself, e.g. "đã dừng bởi người dùng".
    System,
}

/// One log line. `text` keeps its ANSI escape codes; the UI colours them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    pub project_id: String,
    pub process_id: String,
    /// Unix time in milliseconds.
    pub ts: u64,
    pub stream: Stream,
    pub text: String,
}

/// A validation failure tied to one form field, e.g. `field = "processes[1].ports"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

/// Result of validating or saving a project. Saved only when `errors` is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveResult {
    pub errors: Vec<FieldError>,
    /// Non-blocking, e.g. a port also used by another project.
    pub warnings: Vec<String>,
}

/// A script from `package.json`, offered as a process when adding a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptEntry {
    pub name: String,
    /// The script body from `package.json`, for display only.
    pub body: String,
    /// The command Apron will run, e.g. `npm run dev`.
    pub command: String,
}

/// The outside process holding a port.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortHolder {
    pub pid: u32,
    pub name: String,
}
