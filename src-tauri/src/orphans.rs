//! Remember running process groups in `~/.config/apron/state.json`, so groups
//! left behind by a killed Apron can be shown and stopped on the next start.
//!
//! File format: `{"groups": [Orphan, ...]}`.
//!
//! Owner: T8.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orphan {
    pub project_id: String,
    pub process_id: String,
    pub pgid: u32,
    /// Unix time in milliseconds.
    pub started_at: u64,
}

#[derive(Serialize)]
struct StateFileRef<'a> {
    groups: &'a [Orphan],
}

#[derive(Deserialize)]
struct StateFile {
    groups: Vec<Orphan>,
}

/// Replaces the recorded groups with `running` (atomic write via temp file + rename).
pub fn record(path: &Path, running: &[Orphan]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }

    let payload = serde_json::to_vec_pretty(&StateFileRef { groups: running })
        .map_err(|e| format!("serialize {}: {e}", path.display()))?;

    let tmp_path = temp_path_for(path);
    if let Err(e) = fs::write(&tmp_path, payload) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("write {}: {e}", tmp_path.display()));
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "rename {} -> {}: {e}",
            tmp_path.display(),
            path.display()
        ));
    }

    Ok(())
}

/// Recorded groups that are still alive. A missing or broken file gives none.
pub fn recover(path: &Path) -> Vec<Orphan> {
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let Ok(state) = serde_json::from_slice::<StateFile>(&bytes) else {
        return Vec::new();
    };
    state
        .groups
        .into_iter()
        .filter(|orphan| crate::runner::group_alive(orphan.pgid))
        .collect()
}

fn temp_path_for(path: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state.json");
    path.with_file_name(format!(".{name}.tmp.{pid}.{seq}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    fn unique_test_dir(label: &str) -> PathBuf {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "apron-orphans-{label}-{}-{seq}",
            std::process::id()
        ))
    }

    #[test]
    fn round_trip_live_group() {
        let dir = unique_test_dir("round-trip");
        let path = dir.join("nested/state.json");

        let mut child = Command::new("sh")
            .args(["-c", "sleep 300"])
            .process_group(0)
            .spawn()
            .expect("spawn sleep");
        let pgid = child.id();

        let entry = Orphan {
            project_id: "proj-1".into(),
            process_id: "proc-1".into(),
            pgid,
            started_at: 1_700_000_000_000,
        };
        record(&path, std::slice::from_ref(&entry)).expect("record live group");

        let recovered = recover(&path);
        assert_eq!(recovered, vec![entry]);

        let _ = killpg(Pid::from_raw(pgid as i32), Signal::SIGKILL);
        let _ = child.wait();

        assert!(
            recover(&path).is_empty(),
            "killed group should be filtered out"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dead_pgid_filtered_out() {
        let dir = unique_test_dir("dead-pgid");
        let path = dir.join("state.json");

        let mut child = Command::new("sh")
            .args(["-c", "true"])
            .process_group(0)
            .spawn()
            .expect("spawn short-lived process");
        let dead_pgid = child.id();
        let _ = child.wait();

        let entry = Orphan {
            project_id: "proj-dead".into(),
            process_id: "proc-dead".into(),
            pgid: dead_pgid,
            started_at: 1_700_000_000_001,
        };
        record(&path, &[entry]).expect("record dead group");

        assert!(recover(&path).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_and_broken_files_return_empty() {
        let dir = unique_test_dir("broken");
        let missing = dir.join("does-not-exist.json");
        assert!(recover(&missing).is_empty());

        fs::create_dir_all(&dir).expect("create test dir");
        let broken = dir.join("broken.json");
        fs::write(&broken, b"{not valid json").expect("write broken json");
        assert!(recover(&broken).is_empty());

        let wrong_schema = dir.join("wrong.json");
        fs::write(&wrong_schema, b"{}").expect("write wrong schema");
        assert!(recover(&wrong_schema).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
