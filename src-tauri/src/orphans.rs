//! Remember running process groups in `~/.config/apron/state.json`, so groups
//! left behind by a killed Apron can be shown and stopped on the next start.
//!
//! Owner: T8.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orphan {
    pub project_id: String,
    pub process_id: String,
    pub pgid: u32,
    /// Unix time in milliseconds.
    pub started_at: u64,
}

/// Replaces the recorded groups with `running` (atomic write).
pub fn record(path: &Path, running: &[Orphan]) -> Result<(), String> {
    let _ = (path, running);
    Ok(())
}

/// Recorded groups that are still alive. A missing or broken file gives none.
pub fn recover(path: &Path) -> Vec<Orphan> {
    let _ = path;
    Vec::new()
}
