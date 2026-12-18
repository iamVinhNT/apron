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
    pub boot_id: String,
    pub proc_start_time: u64,
}

#[derive(Serialize)]
struct StateFileRef<'a> {
    groups: &'a [Orphan],
}

#[derive(Deserialize)]
struct StateFile {
    groups: Vec<serde_json::Value>,
}

/// Reads the current Linux kernel boot ID from `/proc/sys/kernel/random/boot_id`.
pub(crate) fn current_boot_id() -> Option<String> {
    let raw = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Reads field 22 (`starttime`, in clock ticks) from `/proc/<pid>/stat`,
/// parsing after the last `)` so command names with spaces or `)` are safe.
pub(crate) fn proc_start_time(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close_paren = stat.rfind(')')?;
    let after = stat.get(close_paren + 1..)?;
    // Field 3 (`state`) is index 0 after `)`, so field 22 (`starttime`) is index 19.
    after.split_whitespace().nth(19)?.parse::<u64>().ok()
}

/// Verifies that `pgid` is still alive, we are in the same boot, and the group
/// leader `/proc/<pgid>/stat` has the expected start time.
pub(crate) fn matches_live_group(pgid: u32, boot_id: &str, expected_start_time: u64) -> bool {
    if !crate::runner::group_alive(pgid) {
        return false;
    }
    let Some(cur_boot) = current_boot_id() else {
        return false;
    };
    if cur_boot != boot_id {
        return false;
    }
    proc_start_time(pgid) == Some(expected_start_time)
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

/// Recorded groups that are still alive and match the current boot and leader
/// start time. A missing, broken, or old-format entry gives none.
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
        .filter_map(|val| serde_json::from_value::<Orphan>(val).ok())
        .filter(|orphan| matches_live_group(orphan.pgid, &orphan.boot_id, orphan.proc_start_time))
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
            boot_id: current_boot_id().expect("boot_id"),
            proc_start_time: proc_start_time(pgid).expect("proc_start_time"),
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
    fn wrong_start_time_or_boot_id_dropped() {
        let dir = unique_test_dir("wrong-identity");
        let path = dir.join("state.json");

        let mut child = Command::new("sh")
            .args(["-c", "sleep 300"])
            .process_group(0)
            .spawn()
            .expect("spawn sleep");
        let pgid = child.id();
        let boot_id = current_boot_id().expect("boot_id");
        let start_time = proc_start_time(pgid).expect("proc_start_time");

        let wrong_start = Orphan {
            project_id: "proj-1".into(),
            process_id: "proc-1".into(),
            pgid,
            started_at: 1_700_000_000_000,
            boot_id: boot_id.clone(),
            proc_start_time: start_time.wrapping_add(1),
        };
        record(&path, &[wrong_start]).expect("record wrong start time");
        assert!(
            recover(&path).is_empty(),
            "wrong proc_start_time must be dropped"
        );

        let wrong_boot = Orphan {
            project_id: "proj-1".into(),
            process_id: "proc-1".into(),
            pgid,
            started_at: 1_700_000_000_000,
            boot_id: "00000000-0000-0000-0000-000000000000".into(),
            proc_start_time: start_time,
        };
        record(&path, &[wrong_boot]).expect("record wrong boot id");
        assert!(recover(&path).is_empty(), "wrong boot_id must be dropped");

        let _ = killpg(Pid::from_raw(pgid as i32), Signal::SIGKILL);
        let _ = child.wait();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_format_entry_dropped() {
        let dir = unique_test_dir("old-format");
        fs::create_dir_all(&dir).expect("create test dir");
        let path = dir.join("state.json");
        let pid = std::process::id();
        let old_json = format!(
            r#"{{"groups":[{{"project_id":"proj-1","process_id":"proc-1","pgid":{pid},"started_at":1700000000000}}]}}"#
        );
        fs::write(&path, old_json).expect("write old format");
        assert!(
            recover(&path).is_empty(),
            "old-format entry must be dropped"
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
            boot_id: current_boot_id().expect("boot_id"),
            proc_start_time: 1,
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
