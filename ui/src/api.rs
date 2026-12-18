//! Bindings to the backend commands in `src-tauri/src/commands.rs`.
//!
//! Contract file: only the lead changes it. Uses `window.__TAURI__`
//! (`withGlobalTauri`), so no JS bundler is needed. Outside Tauri (plain
//! `trunk serve`) every call returns `Err` and [`in_tauri`] is false.

use apron_shared::{LogLine, Project, STATE_EVENT, SaveResult, ScriptEntry, Snapshot};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(
        event: &str,
        handler: &Closure<dyn FnMut(JsValue)>,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = Channel)]
    type TauriChannel;

    #[wasm_bindgen(constructor, js_namespace = ["window", "__TAURI__", "core"], js_class = Channel, catch)]
    fn new() -> Result<TauriChannel, JsValue>;

    #[wasm_bindgen(method, setter = onmessage)]
    fn set_onmessage(this: &TauriChannel, handler: &Closure<dyn FnMut(JsValue)>);
}

/// True inside the Tauri webview.
pub fn in_tauri() -> bool {
    js_sys::Reflect::has(&js_sys::global(), &JsValue::from_str("__TAURI__")).unwrap_or(false)
}

fn js_err(e: JsValue) -> String {
    e.as_string()
        .or_else(|| {
            js_sys::Reflect::get(&e, &JsValue::from_str("message"))
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| format!("{e:?}"))
}

fn to_js(value: &impl Serialize) -> Result<JsValue, String> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| e.to_string())
}

fn from_js<T: DeserializeOwned>(value: JsValue) -> Result<T, String> {
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

async fn call<T: DeserializeOwned>(cmd: &str, args: JsValue) -> Result<T, String> {
    if !in_tauri() {
        return Err("Apron backend is not available (not running inside Tauri)".into());
    }
    from_js(tauri_invoke(cmd, args).await.map_err(js_err)?)
}

/// Tauri maps camelCase argument names to the snake_case Rust parameters.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ids<'a> {
    project_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    process_id: Option<&'a str>,
}

fn project(project_id: &str) -> Result<JsValue, String> {
    to_js(&Ids {
        project_id,
        process_id: None,
    })
}

fn process(project_id: &str, process_id: &str) -> Result<JsValue, String> {
    to_js(&Ids {
        project_id,
        process_id: Some(process_id),
    })
}

pub async fn get_snapshot() -> Result<Snapshot, String> {
    call("get_snapshot", JsValue::UNDEFINED).await
}

pub async fn start_project(project_id: &str) -> Result<(), String> {
    call("start_project", project(project_id)?).await
}

pub async fn stop_project(project_id: &str) -> Result<(), String> {
    call("stop_project", project(project_id)?).await
}

pub async fn restart_project(project_id: &str) -> Result<(), String> {
    call("restart_project", project(project_id)?).await
}

pub async fn start_process(project_id: &str, process_id: &str) -> Result<(), String> {
    call("start_process", process(project_id, process_id)?).await
}

pub async fn stop_process(project_id: &str, process_id: &str) -> Result<(), String> {
    call("stop_process", process(project_id, process_id)?).await
}

pub async fn restart_process(project_id: &str, process_id: &str) -> Result<(), String> {
    call("restart_process", process(project_id, process_id)?).await
}

pub async fn start_all() -> Result<(), String> {
    call("start_all", JsValue::UNDEFINED).await
}

pub async fn stop_all() -> Result<(), String> {
    call("stop_all", JsValue::UNDEFINED).await
}

pub async fn mark_seen(project_id: &str) -> Result<(), String> {
    call("mark_seen", project(project_id)?).await
}

pub async fn save_project(p: &Project) -> Result<SaveResult, String> {
    #[derive(Serialize)]
    struct Args<'a> {
        project: &'a Project,
    }
    call("save_project", to_js(&Args { project: p })?).await
}

pub async fn delete_project(project_id: &str) -> Result<(), String> {
    call("delete_project", project(project_id)?).await
}

/// Native folder picker. `Ok(None)` when cancelled.
pub async fn pick_folder() -> Result<Option<String>, String> {
    call("pick_folder", JsValue::UNDEFINED).await
}

pub async fn list_scripts(dir: &str) -> Result<Vec<ScriptEntry>, String> {
    #[derive(Serialize)]
    struct Args<'a> {
        dir: &'a str,
    }
    call("list_scripts", to_js(&Args { dir })?).await
}

/// Returns the kept lines of the project and calls `on_line` for each new one.
/// A new subscription replaces the previous one on the backend.
pub async fn subscribe_logs(
    project_id: &str,
    on_line: impl Fn(LogLine) + 'static,
) -> Result<Vec<LogLine>, String> {
    if !in_tauri() {
        return Err("Apron backend is not available (not running inside Tauri)".into());
    }
    let channel = TauriChannel::new().map_err(js_err)?;
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |value: JsValue| {
        if let Ok(line) = from_js::<LogLine>(value) {
            on_line(line);
        }
    });
    channel.set_onmessage(&handler);
    // ponytail: one small closure leaks per subscription; switching projects
    // is rare. Keep a handle and drop it if subscriptions become frequent.
    handler.forget();

    let args = project(project_id)?;
    js_sys::Reflect::set(&args, &JsValue::from_str("onLine"), &channel).map_err(js_err)?;
    call("subscribe_logs", args).await
}

pub async fn clear_logs(project_id: &str, process_id: Option<&str>) -> Result<(), String> {
    call(
        "clear_logs",
        to_js(&Ids {
            project_id,
            process_id,
        })?,
    )
    .await
}

pub async fn open_web(project_id: &str) -> Result<(), String> {
    call("open_web", project(project_id)?).await
}

pub async fn open_folder(project_id: &str) -> Result<(), String> {
    call("open_folder", project(project_id)?).await
}

pub async fn stop_port_holder(project_id: &str, process_id: &str) -> Result<(), String> {
    call("stop_port_holder", process(project_id, process_id)?).await
}

/// Calls `on_state` with every snapshot the backend emits. Lives for the app's lifetime.
pub async fn listen_state(on_state: impl Fn(Snapshot) + 'static) -> Result<(), String> {
    if !in_tauri() {
        return Err("Apron backend is not available (not running inside Tauri)".into());
    }
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let payload = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .unwrap_or(JsValue::UNDEFINED);
        if let Ok(snapshot) = from_js::<Snapshot>(payload) {
            on_state(snapshot);
        }
    });
    tauri_listen(STATE_EVENT, &handler).await.map_err(js_err)?;
    handler.forget();
    Ok(())
}
