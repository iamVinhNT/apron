//! The single `AppState`: projects, live process states, log buffers, unseen flags,
//! the 2 s port watcher. Emits `apron_shared::STATE_EVENT` with a full snapshot on
//! every change and then calls `crate::tray::refresh`.
//!
//! Owner: T7. Fields are private to this file; other modules use the methods below.
//! Every `stop_*` method blocks until the groups are gone (up to `runner::STOP_GRACE`
//! plus a little), so commands call them off the main thread.

use crate::logs::LogBuffer;
use crate::orphans::Orphan;
use crate::runner::{self, Exit, SpawnSpec};
use crate::{config, orphans, ports, shell_env};
use apron_shared::{
    LogLine, MAX_LOG_LINES, ProcessState, ProcessStatus, Project, STATE_EVENT, SaveResult,
    Snapshot, Stream,
};
use nix::errno::Errno;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::any::Any;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_notification::NotificationExt;

const WATCHER_FAST_TICK: Duration = Duration::from_millis(250);
const PORT_POLL_TICKS: u32 = 8; // 8 * 250ms = 2s
const PORT_HOLDER_KILL_WAIT: Duration = Duration::from_secs(5);

trait AppBridge: Send + Sync {
    fn emit_state(&self, snapshot: &Snapshot);
    fn refresh_tray(&self);
    fn notify(&self, title: &str, body: &str);
}

struct TauriBridge<R: Runtime>(AppHandle<R>);

impl<R: Runtime> AppBridge for TauriBridge<R> {
    fn emit_state(&self, snapshot: &Snapshot) {
        let _ = self.0.emit(STATE_EVENT, snapshot);
    }

    fn refresh_tray(&self) {
        if let Some(wry_app) = (&self.0 as &dyn Any).downcast_ref::<AppHandle<tauri::Wry>>() {
            crate::tray::refresh(wry_app);
        }
    }

    fn notify(&self, title: &str, body: &str) {
        let _ = self
            .0
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
    }
}

struct ProcessEntry {
    state: ProcessState,
    run_id: u64,
    stopped_by_user: bool,
    spawned_at: Option<Instant>,
    orphan_identity: Option<(String, u64)>,
    logs: LogBuffer,
}

impl ProcessEntry {
    fn new(project_id: &str, process_id: &str) -> Self {
        Self {
            state: ProcessState {
                project_id: project_id.to_string(),
                process_id: process_id.to_string(),
                status: ProcessStatus::Stopped,
                pid: None,
                started_at: None,
                detected_ports: Vec::new(),
                from_previous_session: false,
                unseen: false,
            },
            run_id: 0,
            stopped_by_user: false,
            spawned_at: None,
            orphan_identity: None,
            logs: LogBuffer::new(MAX_LOG_LINES),
        }
    }
}

struct Inner {
    projects: Vec<Project>,
    processes: BTreeMap<(String, String), ProcessEntry>,
    config_error: Option<String>,
    needs_restart: Vec<String>,
    log_sub: Option<(String, Channel<LogLine>)>,
    next_run_id: u64,
}

impl Inner {
    fn new() -> Self {
        Self {
            projects: Vec::new(),
            processes: BTreeMap::new(),
            config_error: None,
            needs_restart: Vec::new(),
            log_sub: None,
            next_run_id: 1,
        }
    }

    fn alloc_run_id(&mut self) -> u64 {
        let id = self.next_run_id;
        self.next_run_id = self.next_run_id.wrapping_add(1);
        id
    }

    fn project(&self, project_id: &str) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == project_id)
    }

    fn any_process_active(&self, project_id: &str) -> bool {
        self.processes.iter().any(|((pid, _), entry)| {
            pid == project_id
                && matches!(
                    entry.state.status,
                    ProcessStatus::Starting | ProcessStatus::Running
                )
        })
    }

    fn clear_needs_restart_if_stopped(&mut self, project_id: &str) {
        if !self.any_process_active(project_id) {
            self.needs_restart.retain(|id| id != project_id);
        }
    }

    fn running_orphans(&self) -> Vec<Orphan> {
        self.processes
            .values()
            .filter_map(|entry| {
                let is_active = matches!(
                    entry.state.status,
                    ProcessStatus::Starting | ProcessStatus::Running
                );
                if !is_active {
                    return None;
                }
                let pgid = entry.state.pid?;
                let (boot_id, proc_start_time) = entry.orphan_identity.as_ref()?;
                let started_at = entry.state.started_at.unwrap_or_else(now_ms);
                Some(Orphan {
                    project_id: entry.state.project_id.clone(),
                    process_id: entry.state.process_id.clone(),
                    pgid,
                    started_at,
                    boot_id: boot_id.clone(),
                    proc_start_time: *proc_start_time,
                })
            })
            .collect()
    }

    fn push_system_log(
        &mut self,
        project_id: &str,
        process_id: &str,
        text: String,
    ) -> Option<(Channel<LogLine>, LogLine)> {
        let line = LogLine {
            project_id: project_id.to_string(),
            process_id: process_id.to_string(),
            ts: now_ms(),
            stream: Stream::System,
            text,
        };
        if let Some(entry) = self
            .processes
            .get_mut(&(project_id.to_string(), process_id.to_string()))
        {
            entry.logs.push(line.clone());
        }
        self.log_sub
            .as_ref()
            .filter(|(sub_proj, _)| sub_proj == project_id)
            .map(|(_, chan)| (chan.clone(), line))
    }

    fn snapshot(&self, tray_available: bool, home: &str) -> Snapshot {
        let mut processes = Vec::new();
        for project in &self.projects {
            for proc in &project.processes {
                if let Some(entry) = self.processes.get(&(project.id.clone(), proc.id.clone())) {
                    processes.push(entry.state.clone());
                }
            }
        }
        Snapshot {
            projects: self.projects.clone(),
            processes,
            config_error: self.config_error.clone(),
            needs_restart: self.needs_restart.clone(),
            tray_available,
            home: home.to_string(),
        }
    }
}

pub struct AppState {
    config_dir: PathBuf,
    home: String,
    tray_available: Arc<Mutex<bool>>,
    inner: Arc<Mutex<Inner>>,
    bridge: Arc<Mutex<Option<Arc<dyn AppBridge>>>>,
    login_path: Arc<(Mutex<Option<String>>, Condvar)>,
    shutdown: Arc<AtomicBool>,
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

impl AppState {
    /// `config_dir` holds `projects.json` and `state.json`.
    pub fn new(config_dir: PathBuf) -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        Self {
            config_dir,
            home,
            tray_available: Arc::new(Mutex::new(false)),
            inner: Arc::new(Mutex::new(Inner::new())),
            bridge: Arc::new(Mutex::new(None)),
            login_path: Arc::new((Mutex::new(None), Condvar::new())),
            shutdown: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Called once from `setup`: load or seed the config, recover orphans,
    /// resolve the login PATH, start the port watcher.
    pub fn init<R: Runtime>(&self, app: AppHandle<R>) {
        if let Ok(mut b) = self.bridge.lock() {
            *b = Some(Arc::new(TauriBridge(app)));
        }

        let projects_path = self.projects_path();
        let state_path = self.state_path();
        let load_res = config::load_or_seed(&projects_path, Path::new(&self.home));
        let recovered = orphans::recover(&state_path);

        if let Ok(mut inner) = self.inner.lock() {
            match load_res {
                Ok(projects) => {
                    inner.projects = projects;
                    inner.config_error = None;
                }
                Err(err) => {
                    inner.projects.clear();
                    inner.config_error = Some(err);
                }
            }

            let Inner {
                projects,
                processes,
                ..
            } = &mut *inner;
            processes.clear();
            for project in projects.iter() {
                for proc in &project.processes {
                    processes.insert(
                        (project.id.clone(), proc.id.clone()),
                        ProcessEntry::new(&project.id, &proc.id),
                    );
                }
            }

            for orphan in recovered {
                let key = (orphan.project_id, orphan.process_id);
                if let Some(entry) = inner.processes.get_mut(&key) {
                    entry.state.status = ProcessStatus::Running;
                    entry.state.pid = Some(orphan.pgid);
                    entry.state.started_at = Some(orphan.started_at);
                    entry.state.from_previous_session = true;
                    entry.state.unseen = false;
                    entry.orphan_identity = Some((orphan.boot_id, orphan.proc_start_time));
                }
            }
        }

        // Resolve login PATH on a background thread so startup is not blocked.
        let login_path = Arc::clone(&self.login_path);
        std::thread::spawn(move || {
            let path = shell_env::login_path();
            let (lock, cvar) = &*login_path;
            if let Ok(mut guard) = lock.lock() {
                *guard = Some(path);
                cvar.notify_all();
            }
        });

        self.spawn_watcher();
        self.emit_and_refresh();
    }

    pub fn snapshot(&self) -> Snapshot {
        let tray = self.tray_available();
        self.inner
            .lock()
            .map(|inner| inner.snapshot(tray, &self.home))
            .unwrap_or_else(|_| Snapshot {
                tray_available: tray,
                home: self.home.clone(),
                ..Snapshot::default()
            })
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
        let proc_ids: Vec<String> = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            let project = inner
                .project(project_id)
                .ok_or_else(|| format!("unknown project: {project_id}"))?;
            runner::processes_to_start(project)
                .into_iter()
                .map(|p| p.id.clone())
                .collect()
        };

        for proc_id in proc_ids {
            self.start_process(project_id, &proc_id)?;
        }
        Ok(())
    }

    pub fn stop_project(&self, project_id: &str) -> Result<(), String> {
        let proc_ids: Vec<String> = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            let project = inner
                .project(project_id)
                .ok_or_else(|| format!("unknown project: {project_id}"))?;
            project
                .processes
                .iter()
                .filter(|p| {
                    inner
                        .processes
                        .get(&(project_id.to_string(), p.id.clone()))
                        .is_some_and(|e| {
                            e.state.pid.is_some()
                                || matches!(
                                    e.state.status,
                                    ProcessStatus::Starting | ProcessStatus::Running
                                )
                        })
                })
                .map(|p| p.id.clone())
                .collect()
        };

        let mut first_err: Option<String> = None;
        std::thread::scope(|s| {
            let handles: Vec<_> = proc_ids
                .iter()
                .map(|proc_id| s.spawn(move || self.stop_process(project_id, proc_id)))
                .collect();
            for handle in handles {
                match handle.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) if first_err.is_none() => first_err = Some(e),
                    Err(_) if first_err.is_none() => {
                        first_err = Some("stop_process thread panicked".into());
                    }
                    _ => {}
                }
            }
        });

        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    pub fn restart_project(&self, project_id: &str) -> Result<(), String> {
        self.stop_project(project_id)?;
        self.start_project(project_id)
    }

    pub fn start_process(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        let (project_name, proc_name, command, cwd, declared_ports, env) = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            let project = inner
                .project(project_id)
                .ok_or_else(|| format!("unknown process: {project_id}/{process_id}"))?;
            let proc = project
                .processes
                .iter()
                .find(|p| p.id == process_id)
                .ok_or_else(|| format!("unknown process: {project_id}/{process_id}"))?;
            let key = (project_id.to_string(), process_id.to_string());
            if let Some(entry) = inner.processes.get(&key)
                && matches!(
                    entry.state.status,
                    ProcessStatus::Starting | ProcessStatus::Running
                )
            {
                return Ok(());
            }
            (
                project.name.clone(),
                proc.name.clone(),
                proc.command.clone(),
                runner::resolve_cwd(project, proc),
                proc.ports.clone(),
                proc.env.clone(),
            )
        };

        // Check declared ports before spawning.
        for &port in &declared_ports {
            if ports::is_listening(port) {
                let (pid, name) = match ports::holder(port) {
                    Some(h) => (
                        h.pid,
                        if h.name.is_empty() {
                            "unknown".to_string()
                        } else {
                            h.name
                        },
                    ),
                    None => (0, "unknown".to_string()),
                };
                let mut changed = false;
                if let Ok(mut inner) = self.inner.lock() {
                    let key = (project_id.to_string(), process_id.to_string());
                    if let Some(entry) = inner.processes.get_mut(&key) {
                        let new_status = ProcessStatus::PortBusy {
                            port,
                            pid,
                            name: name.clone(),
                        };
                        if entry.state.status != new_status {
                            if !matches!(entry.state.status, ProcessStatus::PortBusy { .. }) {
                                entry.state.unseen = true;
                            }
                            entry.state.status = new_status;
                            changed = true;
                        }
                    }
                }
                if changed {
                    self.emit_and_refresh();
                }
                return Err(format!("Cổng {port} đang bị {name} (PID {pid}) chiếm"));
            }
        }

        let path_env = self.wait_login_path();

        let (run_id, sys_send) = {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            let key = (project_id.to_string(), process_id.to_string());
            let run_id = inner.alloc_run_id();
            let entry = inner
                .processes
                .get_mut(&key)
                .ok_or_else(|| format!("unknown process: {project_id}/{process_id}"))?;
            if matches!(
                entry.state.status,
                ProcessStatus::Starting | ProcessStatus::Running
            ) {
                return Ok(());
            }
            entry.run_id = run_id;
            entry.stopped_by_user = false;
            entry.spawned_at = Some(Instant::now());
            entry.orphan_identity = None;
            entry.state.status = ProcessStatus::Starting;
            entry.state.pid = None;
            entry.state.started_at = Some(now_ms());
            entry.state.detected_ports.clear();
            entry.state.from_previous_session = false;

            let sys_send = inner.push_system_log(project_id, process_id, format!("$ {command}"));
            (run_id, sys_send)
        };

        if let Some((chan, line)) = sys_send {
            let _ = chan.send(line);
        }

        let has_declared_ports = !declared_ports.is_empty();
        let line_ctx = CallbackCtx::from_state(
            self,
            project_id,
            process_id,
            &project_name,
            &proc_name,
            run_id,
        );
        let exit_ctx = line_ctx.clone();

        let spec = SpawnSpec {
            command: &command,
            cwd: &cwd,
            path_env: &path_env,
            env: &env,
        };

        let spawn_res = runner::spawn(
            &spec,
            move |stream, text| line_ctx.on_line(stream, text, has_declared_ports),
            move |exit| exit_ctx.on_exit(exit),
        );

        match spawn_res {
            Ok(pgid) => {
                let identity = orphans::current_boot_id().zip(orphans::proc_start_time(pgid));
                let orphans_snapshot = if let Ok(mut inner) = self.inner.lock() {
                    let key = (project_id.to_string(), process_id.to_string());
                    if let Some(entry) = inner.processes.get_mut(&key)
                        && entry.run_id == run_id
                        && matches!(
                            entry.state.status,
                            ProcessStatus::Starting | ProcessStatus::Running
                        )
                    {
                        entry.state.pid = Some(pgid);
                        entry.orphan_identity = identity;
                    }
                    Some(inner.running_orphans())
                } else {
                    None
                };
                if let Some(orphans_list) = orphans_snapshot {
                    let _ = orphans::record(&self.state_path(), &orphans_list);
                }
                self.emit_and_refresh();
                Ok(())
            }
            Err(err) => {
                let sys_send = if let Ok(mut inner) = self.inner.lock() {
                    let key = (project_id.to_string(), process_id.to_string());
                    if let Some(entry) = inner.processes.get_mut(&key)
                        && entry.run_id == run_id
                    {
                        entry.state.status = ProcessStatus::Failed { code: None };
                        entry.state.pid = None;
                        entry.state.unseen = true;
                        entry.spawned_at = None;
                    }
                    inner.clear_needs_restart_if_stopped(project_id);
                    inner.push_system_log(project_id, process_id, err.clone())
                } else {
                    None
                };
                if let Some((chan, line)) = sys_send {
                    let _ = chan.send(line);
                }
                self.emit_and_refresh();
                Err(err)
            }
        }
    }

    pub fn stop_process(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        let (run_id, pgid, from_previous_session, orphan_identity, sys_send) = {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            let key = (project_id.to_string(), process_id.to_string());
            let entry = inner
                .processes
                .get_mut(&key)
                .ok_or_else(|| format!("unknown process: {project_id}/{process_id}"))?;
            let pgid = entry.state.pid;
            let was_active = pgid.is_some()
                || matches!(
                    entry.state.status,
                    ProcessStatus::Starting | ProcessStatus::Running
                );
            if !was_active {
                return Ok(());
            }
            entry.stopped_by_user = true;
            let run_id = entry.run_id;
            let from_previous_session = entry.state.from_previous_session;
            let orphan_identity = entry.orphan_identity.clone();
            let sys_send = inner.push_system_log(project_id, process_id, "đã dừng".to_string());
            (
                run_id,
                pgid,
                from_previous_session,
                orphan_identity,
                sys_send,
            )
        };

        if let Some((chan, line)) = sys_send {
            let _ = chan.send(line);
        }

        if let Some(pgid) = pgid {
            let should_kill = if from_previous_session {
                orphan_identity
                    .as_ref()
                    .is_some_and(|(boot_id, start_time)| {
                        orphans::matches_live_group(pgid, boot_id, *start_time)
                    })
            } else {
                true
            };
            if should_kill {
                runner::stop_group(pgid, runner::STOP_GRACE)?;
            }
        }

        let orphans_snapshot = if let Ok(mut inner) = self.inner.lock() {
            let key = (project_id.to_string(), process_id.to_string());
            if let Some(entry) = inner.processes.get_mut(&key)
                && entry.run_id == run_id
            {
                entry.state.status = ProcessStatus::Stopped;
                entry.state.pid = None;
                entry.state.from_previous_session = false;
                entry.orphan_identity = None;
                entry.spawned_at = None;
            }
            inner.clear_needs_restart_if_stopped(project_id);
            Some(inner.running_orphans())
        } else {
            None
        };

        if let Some(orphans_list) = orphans_snapshot {
            let _ = orphans::record(&self.state_path(), &orphans_list);
        }
        self.emit_and_refresh();
        Ok(())
    }

    pub fn restart_process(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        self.stop_process(project_id, process_id)?;
        self.start_process(project_id, process_id)
    }

    pub fn start_all(&self) -> Result<(), String> {
        let project_ids: Vec<String> = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            inner.projects.iter().map(|p| p.id.clone()).collect()
        };

        let mut first_err: Option<String> = None;
        for pid in project_ids {
            if let Err(e) = self.start_project(&pid)
                && first_err.is_none()
            {
                first_err = Some(e);
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Stops every running group. Used by Quit and by closing the window without a tray.
    pub fn stop_all(&self) -> Result<(), String> {
        let active: Vec<(String, String)> = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            inner
                .processes
                .iter()
                .filter(|(_, e)| {
                    e.state.pid.is_some()
                        || matches!(
                            e.state.status,
                            ProcessStatus::Starting | ProcessStatus::Running
                        )
                })
                .map(|((proj, proc_id), _)| (proj.clone(), proc_id.clone()))
                .collect()
        };

        let mut first_err: Option<String> = None;
        std::thread::scope(|s| {
            let handles: Vec<_> = active
                .iter()
                .map(|(proj, proc_id)| s.spawn(move || self.stop_process(proj, proc_id)))
                .collect();
            for handle in handles {
                match handle.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) if first_err.is_none() => first_err = Some(e),
                    Err(_) if first_err.is_none() => {
                        first_err = Some("stop_process thread panicked".into());
                    }
                    _ => {}
                }
            }
        });

        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// The user opened this project: clear its unseen flags.
    pub fn mark_seen(&self, project_id: &str) -> Result<(), String> {
        let changed = {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            if inner.project(project_id).is_none() {
                return Err(format!("unknown project: {project_id}"));
            }
            let mut changed = false;
            for ((pid, _), entry) in &mut inner.processes {
                if pid == project_id && entry.state.unseen {
                    entry.state.unseen = false;
                    changed = true;
                }
            }
            changed
        };

        if changed {
            self.emit_and_refresh();
        }
        Ok(())
    }

    /// Validates, then saves when there are no errors. Adds a new project or
    /// replaces the one with the same id; a running project goes to `needs_restart`.
    pub fn save_project(&self, mut project: Project) -> Result<SaveResult, String> {
        let save_res = {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;

            if inner.config_error.is_some() {
                return Err(format!(
                    "File cấu hình đang bị lỗi, hãy sửa hoặc xóa file {} trước",
                    self.projects_path().display()
                ));
            }

            if project.id.trim().is_empty() {
                let existing_ids: HashSet<String> =
                    inner.projects.iter().map(|p| p.id.clone()).collect();
                project.id = unique_slug(&project.name, "project", &existing_ids);
            }

            let mut used_proc_ids = HashSet::new();
            for proc in &project.processes {
                if !proc.id.trim().is_empty() {
                    used_proc_ids.insert(proc.id.clone());
                }
            }
            for proc in &mut project.processes {
                if proc.id.trim().is_empty() {
                    let id = unique_slug(&proc.name, "process", &used_proc_ids);
                    used_proc_ids.insert(id.clone());
                    proc.id = id;
                }
            }

            let others: Vec<Project> = inner
                .projects
                .iter()
                .filter(|p| p.id != project.id)
                .cloned()
                .collect();
            let mut validation = config::validate(&project, &others);
            if let Some(existing) = inner.project(&project.id) {
                let keep_ids: HashSet<&str> =
                    project.processes.iter().map(|p| p.id.as_str()).collect();
                for old_proc in &existing.processes {
                    if !keep_ids.contains(old_proc.id.as_str())
                        && inner
                            .processes
                            .get(&(project.id.clone(), old_proc.id.clone()))
                            .is_some_and(|e| {
                                matches!(
                                    e.state.status,
                                    ProcessStatus::Starting | ProcessStatus::Running
                                )
                            })
                    {
                        validation.errors.push(apron_shared::FieldError {
                            field: "processes".into(),
                            message: format!("Dừng process {} trước khi xóa nó", old_proc.name),
                        });
                    }
                }
            }
            if !validation.errors.is_empty() {
                return Ok(validation);
            }

            let mut updated_projects = inner.projects.clone();
            if let Some(slot) = updated_projects.iter_mut().find(|p| p.id == project.id) {
                *slot = project.clone();
            } else {
                updated_projects.push(project.clone());
            }

            config::save(&self.projects_path(), &updated_projects)?;
            inner.projects = updated_projects;
            inner.config_error = None;

            let keep_proc_ids: HashSet<String> =
                project.processes.iter().map(|p| p.id.clone()).collect();
            inner.processes.retain(|(proj_id, proc_id), _| {
                proj_id != &project.id || keep_proc_ids.contains(proc_id)
            });

            for proc in &project.processes {
                let key = (project.id.clone(), proc.id.clone());
                inner
                    .processes
                    .entry(key)
                    .or_insert_with(|| ProcessEntry::new(&project.id, &proc.id));
            }

            if inner.any_process_active(&project.id)
                && !inner.needs_restart.iter().any(|id| id == &project.id)
            {
                inner.needs_restart.push(project.id.clone());
            }

            validation
        };

        self.emit_and_refresh();
        Ok(save_res)
    }

    /// Refused while any of its processes runs.
    pub fn delete_project(&self, project_id: &str) -> Result<(), String> {
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            if inner.config_error.is_some() {
                return Err(format!(
                    "File cấu hình đang bị lỗi, hãy sửa hoặc xóa file {} trước",
                    self.projects_path().display()
                ));
            }
            if inner.project(project_id).is_none() {
                return Err(format!("unknown project: {project_id}"));
            }
            if inner.any_process_active(project_id) {
                return Err("Không thể xóa dự án khi đang chạy".into());
            }

            let updated: Vec<Project> = inner
                .projects
                .iter()
                .filter(|p| p.id != project_id)
                .cloned()
                .collect();
            config::save(&self.projects_path(), &updated)?;
            inner.projects = updated;
            inner.processes.retain(|(pid, _), _| pid != project_id);
            inner.needs_restart.retain(|id| id != project_id);
        }

        self.emit_and_refresh();
        Ok(())
    }

    /// Returns the kept lines of the project's processes and streams new ones to
    /// `channel`. Replaces any earlier subscription: one channel is fed at a time.
    pub fn subscribe_logs(
        &self,
        project_id: &str,
        channel: Channel<LogLine>,
    ) -> Result<Vec<LogLine>, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        if inner.project(project_id).is_none() {
            return Err(format!("unknown project: {project_id}"));
        }

        inner.log_sub = Some((project_id.to_string(), channel));

        let mut lines = Vec::new();
        for ((pid, _), entry) in &inner.processes {
            if pid == project_id {
                lines.extend(entry.logs.lines());
            }
        }
        lines.sort_by_key(|line| line.ts);
        Ok(lines)
    }

    /// Clears one process's buffer, or the whole project's when `process_id` is `None`.
    pub fn clear_logs(&self, project_id: &str, process_id: Option<&str>) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        if inner.project(project_id).is_none() {
            return Err(format!("unknown project: {project_id}"));
        }

        match process_id {
            Some(proc_id) => {
                let entry = inner
                    .processes
                    .get_mut(&(project_id.to_string(), proc_id.to_string()))
                    .ok_or_else(|| format!("unknown process: {project_id}/{proc_id}"))?;
                entry.logs.clear();
            }
            None => {
                for ((pid, _), entry) in &mut inner.processes {
                    if pid == project_id {
                        entry.logs.clear();
                    }
                }
            }
        }
        Ok(())
    }

    /// `web_url`, else `http://localhost:<last port of the first process>`.
    pub fn web_url(&self, project_id: &str) -> Result<String, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        let project = inner
            .project(project_id)
            .ok_or_else(|| format!("unknown project: {project_id}"))?;

        if let Some(url) = &project.web_url
            && !url.trim().is_empty()
        {
            return Ok(url.clone());
        }

        let first = project
            .processes
            .first()
            .ok_or_else(|| format!("Dự án {project_id} chưa có process"))?;
        if let Some(&port) = first.ports.last() {
            return Ok(format!("http://localhost:{port}"));
        }
        if let Some(entry) = inner.processes.get(&(project.id.clone(), first.id.clone()))
            && let Some(&port) = entry.state.detected_ports.last()
        {
            return Ok(format!("http://localhost:{port}"));
        }
        Err(format!("Dự án {project_id} chưa có cổng web"))
    }

    pub fn project_dir(&self, project_id: &str) -> Result<PathBuf, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        let project = inner
            .project(project_id)
            .ok_or_else(|| format!("unknown project: {project_id}"))?;
        Ok(PathBuf::from(&project.root_dir))
    }

    /// Kills the outside process recorded in this process's `PortBusy` status.
    pub fn stop_port_holder(&self, project_id: &str, process_id: &str) -> Result<(), String> {
        let (port, pid) = {
            let inner = self
                .inner
                .lock()
                .map_err(|_| "state lock poisoned".to_string())?;
            let key = (project_id.to_string(), process_id.to_string());
            let entry = inner
                .processes
                .get(&key)
                .ok_or_else(|| format!("unknown process: {project_id}/{process_id}"))?;
            match entry.state.status {
                ProcessStatus::PortBusy { port, pid, .. } => (port, pid),
                _ => return Err(format!("Cổng của {project_id}/{process_id} không bị chiếm")),
            }
        };

        let raw_pid = i32::try_from(pid)
            .ok()
            .filter(|&p| p > 0)
            .ok_or_else(|| format!("Không rõ PID đang giữ cổng {port}"))?;
        let nix_pid = Pid::from_raw(raw_pid);

        match kill(nix_pid, Signal::SIGTERM) {
            Ok(()) | Err(Errno::ESRCH) => {}
            Err(e) => return Err(format!("Không thể gửi SIGTERM tới PID {pid}: {e}")),
        }

        let deadline = Instant::now() + PORT_HOLDER_KILL_WAIT;
        while ports::is_listening(port) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }

        if ports::is_listening(port) {
            match kill(nix_pid, Signal::SIGKILL) {
                Ok(()) | Err(Errno::ESRCH) => {}
                Err(e) => return Err(format!("Không thể gửi SIGKILL tới PID {pid}: {e}")),
            }
            let kill_deadline = Instant::now() + Duration::from_secs(1);
            while ports::is_listening(port) && Instant::now() < kill_deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
        }

        if ports::is_listening(port) {
            return Err(format!(
                "Cổng {port} vẫn đang bị chiếm sau khi dừng PID {pid}"
            ));
        }

        if let Ok(mut inner) = self.inner.lock() {
            let key = (project_id.to_string(), process_id.to_string());
            if let Some(entry) = inner.processes.get_mut(&key)
                && matches!(entry.state.status, ProcessStatus::PortBusy { .. })
            {
                entry.state.status = ProcessStatus::Stopped;
            }
        }
        self.emit_and_refresh();
        Ok(())
    }

    fn projects_path(&self) -> PathBuf {
        self.config_dir.join("projects.json")
    }

    fn state_path(&self) -> PathBuf {
        self.config_dir.join("state.json")
    }

    fn wait_login_path(&self) -> String {
        let (lock, cvar) = &*self.login_path;
        let Ok(mut guard) = lock.lock() else {
            return std::env::var("PATH").unwrap_or_default();
        };
        while guard.is_none() {
            match cvar.wait(guard) {
                Ok(g) => guard = g,
                Err(_) => return std::env::var("PATH").unwrap_or_default(),
            }
        }
        guard.clone().unwrap_or_default()
    }

    fn emit_and_refresh(&self) {
        let snapshot = self.snapshot();
        emit_and_refresh_with(&self.bridge, &snapshot);
    }

    fn spawn_watcher(&self) {
        let inner = Arc::clone(&self.inner);
        let bridge = Arc::clone(&self.bridge);
        let tray_available = Arc::clone(&self.tray_available);
        let home = self.home.clone();
        let state_path = self.state_path();
        let shutdown = Arc::clone(&self.shutdown);

        std::thread::spawn(move || {
            let mut tick: u32 = 0;
            while !shutdown.load(Ordering::Relaxed) {
                std::thread::sleep(WATCHER_FAST_TICK);
                if shutdown.load(Ordering::Relaxed) {
                    break;
                }
                tick = tick.wrapping_add(1);
                let poll_ports = tick.is_multiple_of(PORT_POLL_TICKS);

                let (starting_checks, orphan_checks, stopped_port_checks) = {
                    let Ok(guard) = inner.lock() else {
                        continue;
                    };
                    let mut starting = Vec::new();
                    let mut orphans = Vec::new();
                    let mut port_checks = Vec::new();

                    for project in &guard.projects {
                        for proc in &project.processes {
                            let key = (project.id.clone(), proc.id.clone());
                            let Some(entry) = guard.processes.get(&key) else {
                                continue;
                            };
                            match entry.state.status {
                                ProcessStatus::Starting => {
                                    let alive_for = entry
                                        .spawned_at
                                        .map(|t| t.elapsed())
                                        .unwrap_or(Duration::ZERO);
                                    starting.push((
                                        key,
                                        entry.run_id,
                                        proc.ports.clone(),
                                        entry.state.detected_ports.clone(),
                                        alive_for,
                                    ));
                                }
                                ProcessStatus::Running if entry.state.from_previous_session => {
                                    if let Some(pgid) = entry.state.pid {
                                        orphans.push((key, pgid));
                                    }
                                }
                                ProcessStatus::Stopped
                                | ProcessStatus::Done
                                | ProcessStatus::Failed { .. }
                                | ProcessStatus::PortBusy { .. }
                                    if poll_ports && !proc.ports.is_empty() =>
                                {
                                    port_checks.push((key, entry.run_id, proc.ports.clone()));
                                }
                                _ => {}
                            }
                        }
                    }
                    (starting, orphans, port_checks)
                };

                let ready_keys: Vec<_> = starting_checks
                    .into_iter()
                    .filter_map(|(key, run_id, declared, detected, alive_for)| {
                        runner::is_ready(&declared, &detected, alive_for, ports::is_listening)
                            .then_some((key, run_id))
                    })
                    .collect();

                let dead_orphans: Vec<_> = orphan_checks
                    .into_iter()
                    .filter_map(|(key, pgid)| (!runner::group_alive(pgid)).then_some((key, pgid)))
                    .collect();

                let port_results: Vec<_> = stopped_port_checks
                    .into_iter()
                    .map(|(key, run_id, declared)| {
                        let busy = declared.iter().copied().find_map(|port| {
                            if !ports::is_listening(port) {
                                return None;
                            }
                            let (pid, name) = match ports::holder(port) {
                                Some(h) => (
                                    h.pid,
                                    if h.name.is_empty() {
                                        "unknown".to_string()
                                    } else {
                                        h.name
                                    },
                                ),
                                None => (0, "unknown".to_string()),
                            };
                            Some(ProcessStatus::PortBusy { port, pid, name })
                        });
                        (key, run_id, busy)
                    })
                    .collect();

                if ready_keys.is_empty() && dead_orphans.is_empty() && port_results.is_empty() {
                    continue;
                }

                let (changed, orphans_to_record, snapshot) = {
                    let Ok(mut guard) = inner.lock() else {
                        continue;
                    };
                    let mut changed = false;
                    let mut record_orphans = false;

                    for (key, run_id) in ready_keys {
                        if let Some(entry) = guard.processes.get_mut(&key)
                            && entry.run_id == run_id
                            && matches!(entry.state.status, ProcessStatus::Starting)
                        {
                            entry.state.status = ProcessStatus::Running;
                            changed = true;
                        }
                    }

                    for (key, pgid) in dead_orphans {
                        let proj_id = key.0.clone();
                        if let Some(entry) = guard.processes.get_mut(&key)
                            && entry.state.from_previous_session
                            && entry.state.pid == Some(pgid)
                            && matches!(entry.state.status, ProcessStatus::Running)
                        {
                            entry.state.status = ProcessStatus::Stopped;
                            entry.state.pid = None;
                            entry.state.from_previous_session = false;
                            changed = true;
                            record_orphans = true;
                        }
                        guard.clear_needs_restart_if_stopped(&proj_id);
                    }

                    for (key, run_id, busy) in port_results {
                        if let Some(entry) = guard.processes.get_mut(&key)
                            && entry.run_id == run_id
                            && !matches!(
                                entry.state.status,
                                ProcessStatus::Starting | ProcessStatus::Running
                            )
                        {
                            match busy {
                                Some(new_status) => {
                                    if entry.state.status != new_status {
                                        if !matches!(
                                            entry.state.status,
                                            ProcessStatus::PortBusy { .. }
                                        ) {
                                            entry.state.unseen = true;
                                        }
                                        entry.state.status = new_status;
                                        changed = true;
                                    }
                                }
                                None => {
                                    if matches!(entry.state.status, ProcessStatus::PortBusy { .. })
                                    {
                                        entry.state.status = ProcessStatus::Stopped;
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }

                    let orphans_list = record_orphans.then(|| guard.running_orphans());
                    let tray = tray_available.lock().map(|t| *t).unwrap_or(false);
                    let snap = changed.then(|| guard.snapshot(tray, &home));
                    (changed, orphans_list, snap)
                };

                if let Some(list) = orphans_to_record {
                    let _ = orphans::record(&state_path, &list);
                }
                if changed && let Some(snap) = snapshot {
                    emit_and_refresh_with(&bridge, &snap);
                }
            }
        });
    }
}

#[derive(Clone)]
struct CallbackCtx {
    inner: Arc<Mutex<Inner>>,
    bridge: Arc<Mutex<Option<Arc<dyn AppBridge>>>>,
    tray_available: Arc<Mutex<bool>>,
    home: String,
    state_path: PathBuf,
    project_id: String,
    process_id: String,
    project_name: String,
    process_name: String,
    run_id: u64,
}

impl CallbackCtx {
    fn from_state(
        state: &AppState,
        project_id: &str,
        process_id: &str,
        project_name: &str,
        process_name: &str,
        run_id: u64,
    ) -> Self {
        Self {
            inner: Arc::clone(&state.inner),
            bridge: Arc::clone(&state.bridge),
            tray_available: Arc::clone(&state.tray_available),
            home: state.home.clone(),
            state_path: state.state_path(),
            project_id: project_id.to_string(),
            process_id: process_id.to_string(),
            project_name: project_name.to_string(),
            process_name: process_name.to_string(),
            run_id,
        }
    }

    fn on_line(&self, stream: Stream, text: String, has_declared_ports: bool) {
        let line = LogLine {
            project_id: self.project_id.clone(),
            process_id: self.process_id.clone(),
            ts: now_ms(),
            stream,
            text,
        };

        let (chan, snapshot) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let key = (self.project_id.clone(), self.process_id.clone());
            let Some(entry) = guard.processes.get_mut(&key) else {
                return;
            };
            if entry.run_id != self.run_id {
                return;
            }
            entry.logs.push(line.clone());

            let mut port_added = false;
            if !has_declared_ports
                && let Some(port) = ports::port_from_log(&line.text)
                && !entry.state.detected_ports.contains(&port)
            {
                entry.state.detected_ports.push(port);
                port_added = true;
            }

            let chan = guard
                .log_sub
                .as_ref()
                .filter(|(sub_proj, _)| sub_proj == &self.project_id)
                .map(|(_, c)| c.clone());

            let tray = self.tray_available.lock().map(|t| *t).unwrap_or(false);
            let snap = port_added.then(|| guard.snapshot(tray, &self.home));
            (chan, snap)
        };

        if let Some(c) = chan {
            let _ = c.send(line);
        }
        if let Some(snap) = snapshot {
            emit_and_refresh_with(&self.bridge, &snap);
        }
    }

    fn on_exit(self, exit: Exit) {
        let (orphans_list, sys_send, notify_body, snapshot) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let key = (self.project_id.clone(), self.process_id.clone());
            let Some(entry) = guard.processes.get_mut(&key) else {
                return;
            };
            if entry.run_id != self.run_id {
                return;
            }

            let stopped_by_user = entry.stopped_by_user;
            let status = runner::status_after_exit(exit, stopped_by_user);
            entry.state.status = status.clone();
            entry.state.pid = None;
            entry.spawned_at = None;
            if matches!(status, ProcessStatus::Failed { .. }) {
                entry.state.unseen = true;
            }

            let sys_send = if !stopped_by_user {
                let msg = match exit {
                    Exit::Code(code) => format!("thoát với mã {code}"),
                    Exit::Signal(sig) => format!("thoát do tín hiệu {sig}"),
                };
                guard.push_system_log(&self.project_id, &self.process_id, msg)
            } else {
                None
            };

            guard.clear_needs_restart_if_stopped(&self.project_id);

            let notify_body = match status {
                ProcessStatus::Failed { code } => {
                    let code_str = code
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "?".to_string());
                    Some(format!(
                        "{}/{} dừng với mã {code_str}",
                        self.project_name, self.process_name
                    ))
                }
                _ => None,
            };

            let tray = self.tray_available.lock().map(|t| *t).unwrap_or(false);
            let snap = guard.snapshot(tray, &self.home);
            (guard.running_orphans(), sys_send, notify_body, snap)
        };

        let _ = orphans::record(&self.state_path, &orphans_list);
        if let Some((chan, line)) = sys_send {
            let _ = chan.send(line);
        }
        if let Some(body) = notify_body
            && let Some(b) = self.bridge.lock().ok().and_then(|g| g.clone())
        {
            b.notify("Apron", &body);
        }
        emit_and_refresh_with(&self.bridge, &snapshot);
    }
}

fn emit_and_refresh_with(bridge: &Mutex<Option<Arc<dyn AppBridge>>>, snapshot: &Snapshot) {
    let b = bridge.lock().ok().and_then(|g| g.clone());
    if let Some(b) = b {
        b.emit_state(snapshot);
        b.refresh_tray();
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn unique_slug(name: &str, fallback: &str, existing: &HashSet<String>) -> String {
    let mut base = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !base.is_empty() {
            base.push('-');
            prev_dash = true;
        }
    }
    while base.ends_with('-') {
        base.pop();
    }
    if base.is_empty() {
        base = fallback.to_string();
    }
    if !existing.contains(&base) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}
