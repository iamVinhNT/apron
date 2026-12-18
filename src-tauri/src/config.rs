//! Read, write and validate `~/.config/apron/projects.json`; seed it on first run.
//!
//! Owner: T2. `state.json` belongs to `orphans`, not to this module.

use apron_shared::{Project, SaveResult, ScriptEntry};
use std::path::{Path, PathBuf};

/// `$XDG_CONFIG_HOME/apron`, else `$HOME/.config/apron`.
pub fn config_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir).join("apron"));
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home).join(".config").join("apron"))
}

/// Reads `path`. A missing file is created from [`seed`]; a broken file is left
/// untouched and the error names the path.
pub fn load_or_seed(path: &Path, home: &Path) -> Result<Vec<Project>, String> {
    let _ = (path, home);
    Err("config::load_or_seed is not implemented yet (T2)".into())
}

/// The three sample projects from the design, rooted under `home/DEV`.
pub fn seed(home: &Path) -> Vec<Project> {
    let _ = home;
    Vec::new()
}

/// Writes atomically (temp file, then rename), creating the parent directory.
pub fn save(path: &Path, projects: &[Project]) -> Result<(), String> {
    let _ = (path, projects);
    Err("config::save is not implemented yet (T2)".into())
}

/// Checks `project` against the others (the list without `project` itself).
/// Errors: missing directory, duplicate name, no process, port outside 1–65535.
/// Warnings: a port also declared by another project.
pub fn validate(project: &Project, others: &[Project]) -> SaveResult {
    let _ = (project, others);
    SaveResult::default()
}

/// Scripts from `dir/package.json`, each run as `npm run <name>`.
/// A directory without `package.json` gives an empty list.
pub fn package_scripts(dir: &Path) -> Result<Vec<ScriptEntry>, String> {
    let _ = dir;
    Ok(Vec::new())
}
