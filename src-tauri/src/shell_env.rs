//! The login shell's PATH, so `npm` from nvm is found even when Apron starts from an icon.
//!
//! Owner: T3.

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LOGIN_PATH_TIMEOUT: Duration = Duration::from_secs(3);

/// Runs `$SHELL -ilc 'printf %s "$PATH"'` once with a 3 s timeout; on failure
/// returns the current PATH plus the newest nvm `bin` directory.
pub fn login_path() -> String {
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "/bin/bash".to_string());

    if let Some(path) = probe_login_shell(&shell, LOGIN_PATH_TIMEOUT) {
        return path;
    }

    let current = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    fallback_path(&current, home.as_deref())
}

fn probe_login_shell(shell: &str, timeout: Duration) -> Option<String> {
    let mut child = Command::new(shell)
        .args(["-ilc", "printf %s \"$PATH\""])
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let pgid = i32::try_from(child.id()).ok().map(Pid::from_raw);
    let stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut out) = stdout {
            let _ = out.read_to_string(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                let now = Instant::now();
                if now >= deadline {
                    if let Some(pid) = pgid {
                        let _ = killpg(pid, Signal::SIGKILL);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25).min(deadline - now));
            }
            Err(_) => {
                if let Some(pid) = pgid {
                    let _ = killpg(pid, Signal::SIGKILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };

    let status = status?;
    if !status.success() {
        return None;
    }
    let output = reader.join().ok()?;
    let trimmed = output.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn fallback_path(current_path: &str, home: Option<&Path>) -> String {
    let Some(nvm_bin) = home.and_then(newest_nvm_bin) else {
        return current_path.to_string();
    };
    let nvm_str = nvm_bin.to_string_lossy();
    if current_path.is_empty() {
        return nvm_str.into_owned();
    }
    if current_path
        .split(':')
        .any(|entry| entry == nvm_str.as_ref())
    {
        return current_path.to_string();
    }
    format!("{nvm_str}:{current_path}")
}

fn newest_nvm_bin(home: &Path) -> Option<PathBuf> {
    let versions_dir = home.join(".nvm/versions/node");
    let entries = std::fs::read_dir(versions_dir).ok()?;

    let mut best: Option<(Vec<u64>, PathBuf)> = None;
    for entry in entries.flatten() {
        let bin_dir = entry.path().join("bin");
        if !bin_dir.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let Some(ver) = parse_version(&name.to_string_lossy()) else {
            continue;
        };
        let replace = match &best {
            None => true,
            Some((best_ver, _)) => ver > *best_ver,
        };
        if replace {
            best = Some((ver, bin_dir));
        }
    }

    best.map(|(_, path)| path)
}

fn parse_version(name: &str) -> Option<Vec<u64>> {
    let trimmed = name
        .strip_prefix('v')
        .or_else(|| name.strip_prefix('V'))
        .unwrap_or(name);
    if trimmed.is_empty() {
        return None;
    }
    trimmed
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_home(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "apron-shell-env-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nvm_versions_are_compared_numerically() {
        let home = temp_home("nvm-num");
        for ver in ["v9.11.2", "v18.20.1", "v20.2.0", "v20.11.1", "not-a-ver"] {
            std::fs::create_dir_all(home.join(format!(".nvm/versions/node/{ver}/bin"))).unwrap();
        }

        let got = fallback_path("/usr/bin:/bin", Some(&home));
        let expected_bin = home.join(".nvm/versions/node/v20.11.1/bin");
        assert_eq!(got, format!("{}:/usr/bin:/bin", expected_bin.display()));

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn probe_times_out_and_kills_slow_shell() {
        let dir = temp_home("slow-shell");
        let script = dir.join("slow.sh");
        std::fs::write(&script, "#!/bin/sh\nsleep 10\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&script).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&script, perms).unwrap();
        }

        let start = Instant::now();
        let res = probe_login_shell(script.to_str().unwrap(), Duration::from_millis(150));
        assert!(res.is_none());
        assert!(start.elapsed() < Duration::from_secs(2));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn login_path_returns_non_empty() {
        assert!(!login_path().is_empty());
    }
}
