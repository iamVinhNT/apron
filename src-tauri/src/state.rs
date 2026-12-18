//! The single `AppState`: projects, live process states, log buffers, unseen flags,
//! the 2 s port watcher. Emits `apron_shared::STATE_EVENT` with a full snapshot on
//! every change and then calls `crate::tray::refresh`.
//!
//! Owner: T7. Fields are private to this file; other modules use the methods below.
//! Every `stop_*` method blocks until the groups are gone (up to `runner::STOP_GRACE`
//! plus a little), so commands call them off the main thread.

use apron_shared::{LogLine, Project, SaveResult, Snapshot};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::AppHandle;
use tauri::ipc::Channel;

pub struct AppState {
    config_dir: PathBuf,
    tray_available: Mutex<bool>,
}

impl AppState {
    /// `config_dir` holds `projects.json` and `state.json`.
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            config_dir,
            tray_available: Mutex::new(false),
        }
    }

    /// Called once from `setup`: load or seed the config, recover orphans,
    /// resolve the login PATH, start the port watcher.
    pub fn init(&self, app: AppHandle) {
        let _ = (app, &self.config_dir);
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            tray_available: self.tray_available(),
            ..Snapshot::default()
        }
    }

    pub fn tray_available(&self) -> bool {
        self.tray_available.lock().map(|t| *t).unwrap_or(false)
    }

    pub fn set_tray_available(&self, available: bool) {
        if let Ok(mut t) = self.tray_available.lock() {
            *t = available;
        }
    }

    pub fn start_project(&self, project_id: &str) -> Result<(), String> {
        Err(format!("unknown project: {project_id}"))
    }

    pub fn stop_project(&self, project_id: &str) -> Result<(), String> {
        Err(format!("unknown project: {project_id}"))
    }

    pub fn restart_project(&self, project_id: &str) -> Result<(), String> {
        Err(format!("unknown project: {project_id}"))
    }

    pub fn start_process(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        Err(format!("unknown process: {project_id}/{process_id}"))
    }

    pub fn stop_process(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        Err(format!("unknown process: {project_id}/{process_id}"))
    }

    pub fn restart_process(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        Err(format!("unknown process: {project_id}/{process_id}"))
    }

    pub fn start_all(&self) -> Result<(), String> {
        Ok(())
    }

    /// Stops every running group. Used by Quit and by closing the window without a tray.
    pub fn stop_all(&self) -> Result<(), String> {
        Ok(())
    }

    /// The user opened this project: clear its unseen flags.
    pub fn mark_seen(&self, project_id: &str) -> Result<(), String> {
        Err(format!("unknown project: {project_id}"))
    }

    /// Validates, then saves when there are no errors. Adds a new project or
    /// replaces the one with the same id; a running project goes to `needs_restart`.
    pub fn save_project(&self, project: Project) -> Result<SaveResult, String> {
        let _ = project;
        Err("save_project is not implemented yet (T7)".into())
    }

    /// Refused while any of its processes runs.
    pub fn delete_project(&self, project_id: &str) -> Result<(), String> {
        Err(format!("unknown project: {project_id}"))
    }

    /// Returns the kept lines of the project's processes and streams new ones to
    /// `channel`. Replaces any earlier subscription: one channel is fed at a time.
    pub fn subscribe_logs(
        &self,
        project_id: &str,
        channel: Channel<LogLine>,
    ) -> Result<Vec<LogLine>, String> {
        let _ = channel;
        Err(format!("unknown project: {project_id}"))
    }

    /// Clears one process's buffer, or the whole project's when `process_id` is `None`.
    pub fn clear_logs(&self, project_id: &str, process_id: Option<&str>) -> Result<(), String> {
        let _ = process_id;
        Err(format!("unknown project: {project_id}"))
    }

    /// `web_url`, else `http://localhost:<last port of the first process>`.
    pub fn web_url(&self, project_id: &str) -> Result<String, String> {
        Err(format!("unknown project: {project_id}"))
    }

    pub fn project_dir(&self, project_id: &str) -> Result<PathBuf, String> {
        Err(format!("unknown project: {project_id}"))
    }

    /// Kills the outside process recorded in this process's `PortBusy` status.
    pub fn stop_port_holder(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        Err(format!("unknown process: {project_id}/{process_id}"))
    }
}
