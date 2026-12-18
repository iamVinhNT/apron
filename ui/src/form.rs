//! Add / edit / delete a project: folder picker, scripts from `package.json`,
//! process rows (name, command, cwd, ports, env, start-with-project), errors at
//! each field, duplicate-port warning, "chạy lại để áp dụng", guarded delete.
//!
//! Owner: T9.

use apron_shared::Project;
use leptos::prelude::*;

/// `initial = None` adds a project. `others` are the other projects (for
/// duplicate checks shown before saving). `running` blocks delete.
#[component]
pub fn ProjectForm(
    initial: Option<Project>,
    others: Vec<Project>,
    running: bool,
    on_close: Callback<()>,
) -> impl IntoView {
    let _ = (others, running);
    let title = if initial.is_some() {
        "Sửa dự án"
    } else {
        "Thêm dự án"
    };
    view! {
        <div class="form" role="dialog" aria-label=title>
            <h2>{title}</h2>
            <button type="button" on:click=move |_| on_close.run(())>"Đóng"</button>
        </div>
    }
}
