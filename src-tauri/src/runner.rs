//! Spawn each process in its own process group, stream its output, stop the whole group.
//!
//! Owner: T3.

use apron_shared::{Process, ProcessStatus, Project, Stream};
use nix::errno::Errno;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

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
    let mut child = Command::new("bash")
        .arg("-c")
        .arg(spec.command)
        .current_dir(spec.cwd)
        .env("PATH", spec.path_env)
        .envs(spec.env)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!(
                "failed to spawn `{}` in `{}`: {e}",
                spec.command,
                spec.cwd.display()
            )
        })?;

    let pid = child.id();
    let on_line = Arc::new(on_line);

    if let Some(stdout) = child.stdout.take() {
        spawn_reader(stdout, Stream::Stdout, Arc::clone(&on_line));
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_reader(stderr, Stream::Stderr, on_line);
    }

    std::thread::spawn(move || {
        let exit = match child.wait() {
            Ok(status) => {
                if let Some(code) = status.code() {
                    Exit::Code(code)
                } else if let Some(sig) = status.signal() {
                    Exit::Signal(sig)
                } else {
                    Exit::Code(-1)
                }
            }
            Err(_) => Exit::Code(-1),
        };
        on_exit(exit);
    });

    Ok(pid)
}

fn spawn_reader<R: Read + Send + 'static>(
    pipe: R,
    stream: Stream,
    on_line: Arc<impl Fn(Stream, String) + Send + Sync + 'static>,
) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if buf.ends_with(b"\n") {
                        buf.pop();
                    }
                    if buf.ends_with(b"\r") {
                        buf.pop();
                    }
                    let line = String::from_utf8_lossy(&buf).into_owned();
                    on_line(stream, line);
                }
            }
        }
    });
}

/// Sends SIGTERM to group `pgid`, waits up to `grace`, then SIGKILL. Blocks
/// until the group is gone. A group that is already gone is not an error.
pub fn stop_group(pgid: u32, grace: Duration) -> Result<(), String> {
    let Ok(raw_pgid) = i32::try_from(pgid) else {
        return Err(format!("invalid process group id: {pgid}"));
    };
    if raw_pgid <= 0 {
        return Err(format!("invalid process group id: {pgid}"));
    }
    let pid = Pid::from_raw(raw_pgid);

    match killpg(pid, Signal::SIGTERM) {
        Ok(()) => {}
        Err(Errno::ESRCH) => return Ok(()),
        Err(e) => return Err(format!("failed to send SIGTERM to group {pgid}: {e}")),
    }

    let poll_interval = Duration::from_millis(100);
    let deadline = Instant::now() + grace;
    while group_alive(pgid) {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        std::thread::sleep(poll_interval.min(deadline - now));
    }

    if !group_alive(pgid) {
        return Ok(());
    }

    match killpg(pid, Signal::SIGKILL) {
        Ok(()) => {}
        Err(Errno::ESRCH) => return Ok(()),
        Err(e) => return Err(format!("failed to send SIGKILL to group {pgid}: {e}")),
    }

    let kill_deadline = Instant::now() + Duration::from_secs(2);
    while group_alive(pgid) {
        let now = Instant::now();
        if now >= kill_deadline {
            return Err(format!("process group {pgid} still alive after SIGKILL"));
        }
        std::thread::sleep(Duration::from_millis(50).min(kill_deadline - now));
    }

    Ok(())
}

/// True while any process of group `pgid` is alive.
pub fn group_alive(pgid: u32) -> bool {
    let Ok(raw_pgid) = i32::try_from(pgid) else {
        return false;
    };
    if raw_pgid <= 0 {
        return false;
    }
    match killpg(Pid::from_raw(raw_pgid), None) {
        Ok(()) | Err(Errno::EPERM) => true,
        Err(_) => false,
    }
}

/// Status after `exit`: code 0 → Done; the user stopped it → Stopped; else Failed.
pub fn status_after_exit(exit: Exit, stopped_by_user: bool) -> ProcessStatus {
    if stopped_by_user {
        return ProcessStatus::Stopped;
    }
    match exit {
        Exit::Code(0) => ProcessStatus::Done,
        Exit::Code(code) => ProcessStatus::Failed { code: Some(code) },
        Exit::Signal(_) => ProcessStatus::Failed { code: None },
    }
}

/// Starting → Running: every declared port listens; with no declared port, a
/// port was caught from the log or the process has lived for [`STARTUP_GRACE`].
pub fn is_ready(
    declared: &[u16],
    detected: &[u16],
    alive_for: Duration,
    listening: impl Fn(u16) -> bool,
) -> bool {
    if !declared.is_empty() {
        declared.iter().all(|&port| listening(port))
    } else {
        !detected.is_empty() || alive_for >= STARTUP_GRACE
    }
}

/// Processes started by "run project": those with `start_with_project = true`.
pub fn processes_to_start(project: &Project) -> Vec<&Process> {
    project
        .processes
        .iter()
        .filter(|p| p.start_with_project)
        .collect()
}

/// The process `cwd`, relative to the project's `root_dir`, or `root_dir` itself.
pub fn resolve_cwd(project: &Project, process: &Process) -> PathBuf {
    match &process.cwd {
        Some(cwd) if !cwd.is_empty() => {
            let p = Path::new(cwd);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                Path::new(&project.root_dir).join(p)
            }
        }
        _ => PathBuf::from(&project.root_dir),
    }
}
