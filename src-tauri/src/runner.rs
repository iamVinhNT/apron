//! Spawn each process in its own process group, stream its output, stop the whole group.
//!
//! Owner: T3.

use apron_shared::{Process, ProcessStatus, Project, Stream};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// SIGTERM, then SIGKILL after this long.
pub const STOP_GRACE: Duration = Duration::from_secs(8);

/// A process without declared ports counts as running after this long alive.
pub const STARTUP_GRACE: Duration = Duration::from_secs(3);

/// How a spawned process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    Signal(i32),
}

/// What to spawn. Built by the caller from a [`Process`] and its [`Project`].
pub struct SpawnSpec<'a> {
    pub command: &'a str,
    pub cwd: &'a Path,
    /// The login-shell PATH from `shell_env::login_path`.
    pub path_env: &'a str,
    pub env: &'a BTreeMap<String, String>,
}

/// Spawns `bash -c <command>` as the leader of a new process group and returns
/// its pid (which is also the group id). `on_line` gets every stdout/stderr line
/// from reader threads; `on_exit` runs once from a waiter thread.
pub fn spawn(
    spec: &SpawnSpec<'_>,
    on_line: impl Fn(Stream, String) + Send + Sync + 'static,
    on_exit: impl FnOnce(Exit) + Send + 'static,
) -> Result<u32, String> {
    let _ = (spec, on_line, on_exit);
    Err("runner::spawn is not implemented yet (T3)".into())
}

/// Sends SIGTERM to group `pgid`, waits up to `grace`, then SIGKILL. Blocks
/// until the group is gone. A group that is already gone is not an error.
pub fn stop_group(pgid: u32, grace: Duration) -> Result<(), String> {
    let _ = (pgid, grace);
    Err("runner::stop_group is not implemented yet (T3)".into())
}

/// True while any process of group `pgid` is alive.
pub fn group_alive(pgid: u32) -> bool {
    let _ = pgid;
    false
}

/// Status after `exit`: code 0 → Done; the user stopped it → Stopped; else Failed.
pub fn status_after_exit(exit: Exit, stopped_by_user: bool) -> ProcessStatus {
    let _ = (exit, stopped_by_user);
    ProcessStatus::Stopped
}

/// Starting → Running: every declared port listens; with no declared port, a
/// port was caught from the log or the process has lived for [`STARTUP_GRACE`].
pub fn is_ready(
    declared: &[u16],
    detected: &[u16],
    alive_for: Duration,
    listening: impl Fn(u16) -> bool,
) -> bool {
    let _ = (declared, detected, alive_for, listening);
    false
}

/// Processes started by "run project": those with `start_with_project = true`.
pub fn processes_to_start(project: &Project) -> Vec<&Process> {
    let _ = project;
    Vec::new()
}

/// The process `cwd`, relative to the project's `root_dir`, or `root_dir` itself.
pub fn resolve_cwd(project: &Project, process: &Process) -> PathBuf {
    let _ = process;
    PathBuf::from(&project.root_dir)
}
