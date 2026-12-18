//! Tauri commands. They take project and process ids only, never a shell command
//! to run. An unknown id is an error.
//!
//! Owner: T7. The UI binds them in `ui/src/api.rs` (camelCase argument names).
//! They are `async` so that blocking work (stop waits up to 8 s) stays off the main thread.

use crate::state::AppState;
use apron_shared::{LogLine, Project, SaveResult, ScriptEntry, Snapshot};
use tauri::State;
use tauri::ipc::Channel;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub async fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    Ok(state.snapshot())
}

#[tauri::command]
pub async fn start_project(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    state.start_project(&project_id)
}

#[tauri::command]
pub async fn stop_project(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    state.stop_project(&project_id)
}

#[tauri::command]
pub async fn restart_project(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    state.restart_project(&project_id)
}

#[tauri::command]
pub async fn start_process(
    state: State<'_, AppState>,
    project_id: String,
    process_id: String,
) -> Result<(), String> {
    state.start_process(&project_id, &process_id)
}

#[tauri::command]
pub async fn stop_process(
    state: State<'_, AppState>,
    project_id: String,
    process_id: String,
) -> Result<(), String> {
    state.stop_process(&project_id, &process_id)
}

#[tauri::command]
pub async fn restart_process(
    state: State<'_, AppState>,
    project_id: String,
    process_id: String,
) -> Result<(), String> {
    state.restart_process(&project_id, &process_id)
}

#[tauri::command]
pub async fn start_all(state: State<'_, AppState>) -> Result<(), String> {
    state.start_all()
}

#[tauri::command]
pub async fn stop_all(state: State<'_, AppState>) -> Result<(), String> {
    state.stop_all()
}

#[tauri::command]
pub async fn mark_seen(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    state.mark_seen(&project_id)
}

#[tauri::command]
pub async fn save_project(
    state: State<'_, AppState>,
    project: Project,
) -> Result<SaveResult, String> {
    state.save_project(project)
}

#[tauri::command]
pub async fn delete_project(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    state.delete_project(&project_id)
}

/// Native folder picker (plugin-dialog, called from Rust). `None` when cancelled.
#[tauri::command]
pub async fn pick_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let picked =
        tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
            .await
            .map_err(|e| format!("Không thể mở hộp thoại chọn thư mục: {e}"))?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned()))
}

/// Scripts from `<dir>/package.json` for the add-project form.
#[tauri::command]
pub async fn list_scripts(dir: String) -> Result<Vec<ScriptEntry>, String> {
    crate::config::package_scripts(std::path::Path::new(&dir))
}

#[tauri::command]
pub async fn subscribe_logs(
    state: State<'_, AppState>,
    project_id: String,
    on_line: Channel<LogLine>,
) -> Result<Vec<LogLine>, String> {
    state.subscribe_logs(&project_id, on_line)
}

#[tauri::command]
pub async fn clear_logs(
    state: State<'_, AppState>,
    project_id: String,
    process_id: Option<String>,
) -> Result<(), String> {
    state.clear_logs(&project_id, process_id.as_deref())
}

/// Opens the project's web URL in the browser (plugin-opener, called from Rust).
#[tauri::command]
pub async fn open_web(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<(), String> {
    let url = state.web_url(&project_id)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Không thể mở trình duyệt: {e}"))
}

/// Opens the project's directory in the file manager (plugin-opener, called from Rust).
#[tauri::command]
pub async fn open_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<(), String> {
    let dir = state.project_dir(&project_id)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Không thể mở thư mục: {e}"))
}

/// After the user agrees: kill the outside process holding this process's port.
#[tauri::command]
pub async fn stop_port_holder(
    state: State<'_, AppState>,
    project_id: String,
    process_id: String,
) -> Result<(), String> {
    state.stop_port_holder(&project_id, &process_id)
}
