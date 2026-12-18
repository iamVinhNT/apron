//! Log viewer: tabs All | each process, ANSI colours, Ctrl+F search, errors-only
//! filter, scroll lock when the user scrolls up, copy, clear; renders only the
//! visible lines.
//!
//! Owner: T6.

use crate::ansi;
use crate::icons::{IconButton, IconName};
use crate::view;
use apron_shared::{LogLine, Project, Stream};
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

const LINE_HEIGHT: f64 = 22.0;
const OVERSCAN: usize = 15;

fn has_error_keyword(lower: &str) -> bool {
    if lower.contains("err!") || lower.contains("fatal") || lower.contains("panic") {
        return true;
    }
    let mut offset = 0;
    while let Some(rel) = lower[offset..].find("error") {
        let idx = offset + rel;
        let before = lower[..idx].trim_end();
        let zero_or_no = before
            .rsplit(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .is_some_and(|tok| tok == "0" || tok == "no");
        if !zero_or_no {
            return true;
        }
        offset = idx + "error".len();
    }
    false
}

fn is_error_line(line: &LogLine, stripped: &str) -> bool {
    if line.stream == Stream::Stderr {
        return true;
    }
    has_error_keyword(&stripped.to_ascii_lowercase())
}

fn span_class(span: &ansi::Span) -> String {
    let mut cls = String::new();
    if let Some(fg) = span.fg {
        cls.push_str(&format!("fg-{fg}"));
    }
    if let Some(bg) = span.bg {
        if !cls.is_empty() {
            cls.push(' ');
        }
        cls.push_str(&format!("bg-{bg}"));
    }
    if span.bold {
        if !cls.is_empty() {
            cls.push(' ');
        }
        cls.push('b');
    }
    cls
}

/// Renders `text`, wrapping case-insensitive occurrences of `query_lower` in `<mark class="log-hit">`.
fn render_highlighted(text: &str, query_lower: &str) -> AnyView {
    if query_lower.is_empty() {
        return text.to_string().into_any();
    }
    let lower = text.to_ascii_lowercase();
    let mut parts: Vec<AnyView> = Vec::new();
    let mut last = 0;
    let q_len = query_lower.len();

    while let Some(rel) = lower[last..].find(query_lower) {
        let start = last + rel;
        let end = (start + q_len).min(text.len());
        if start > last {
            parts.push(text[last..start].to_string().into_any());
        }
        if text.is_char_boundary(start) && text.is_char_boundary(end) {
            parts.push(
                view! { <mark class="log-hit">{text[start..end].to_string()}</mark> }.into_any(),
            );
        } else {
            parts.push(text[start..].to_string().into_any());
            last = text.len();
            break;
        }
        last = end;
    }
    if last < text.len() {
        parts.push(text[last..].to_string().into_any());
    }
    parts.into_any()
}

fn focus_sibling_tab(ev: &ev::KeyboardEvent, dir: isize, to_edge: Option<bool>) {
    let Some(target) = ev
        .current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let next_el = match to_edge {
        Some(false) => target
            .parent_element()
            .and_then(|p| p.first_element_child()),
        Some(true) => target.parent_element().and_then(|p| p.last_element_child()),
        None if dir < 0 => target
            .previous_element_sibling()
            .or_else(|| target.parent_element().and_then(|p| p.last_element_child())),
        None => target.next_element_sibling().or_else(|| {
            target
                .parent_element()
                .and_then(|p| p.first_element_child())
        }),
    };
    if let Some(el) = next_el.and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
        let _ = el.focus();
        el.click();
    }
}

/// `lines` holds every kept line of the selected project, oldest first.
/// `on_clear` gets the process id of the open tab, or `None` for "Tất cả".
#[component]
pub fn LogView(
    project: Signal<Option<Project>>,
    lines: Signal<Vec<LogLine>>,
    on_clear: Callback<Option<String>>,
) -> impl IntoView {
    let active_tab = RwSignal::new(None::<String>);
    let search_query = RwSignal::new(String::new());
    let errors_only = RwSignal::new(false);
    let auto_scroll = RwSignal::new(true);
    let scroll_top = RwSignal::new(0.0_f64);
    let viewport_height = RwSignal::new(500.0_f64);

    let search_ref = NodeRef::<html::Input>::new();
    let log_ref = NodeRef::<html::Div>::new();

    // Reset tab if the selected project changes and no longer contains the open process.
    Effect::new(move |_| {
        let proj = project.get();
        let tab = active_tab.get_untracked();
        if let Some(proc_id) = tab {
            let valid = proj
                .as_ref()
                .is_some_and(|p| p.processes.iter().any(|pr| pr.id == proc_id));
            if !valid {
                active_tab.set(None);
            }
        }
    });

    // Global Ctrl+F focuses the log search input.
    let handle = window_event_listener(ev::keydown, move |ev| {
        if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("f") {
            ev.prevent_default();
            if let Some(input) = search_ref.get()
                && let Ok(el) = input.dyn_into::<web_sys::HtmlElement>()
            {
                let _ = el.focus();
            }
        }
    });
    on_cleanup(move || drop(handle));

    let filtered = Memo::new(move |_| {
        let tab = active_tab.get();
        let err_only = errors_only.get();
        let q = search_query.get().trim().to_ascii_lowercase();
        lines.with(|all| {
            all.iter()
                .filter(|line| {
                    if let Some(ref pid) = tab
                        && &line.process_id != pid
                    {
                        return false;
                    }
                    if !err_only && q.is_empty() {
                        return true;
                    }
                    let stripped = ansi::strip(&line.text);
                    if err_only && !is_error_line(line, &stripped) {
                        return false;
                    }
                    if !q.is_empty() && !stripped.to_ascii_lowercase().contains(&q) {
                        return false;
                    }
                    true
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    // Keep pinned to the bottom when auto_scroll is active.
    Effect::new(move |_| {
        let _len = filtered.with(|f| f.len());
        if auto_scroll.get()
            && let Some(el) = log_ref.get()
        {
            request_animation_frame(move || {
                let sh = el.scroll_height();
                el.set_scroll_top(sh);
                scroll_top.set(el.scroll_top() as f64);
                let ch = el.client_height() as f64;
                if ch > 0.0 {
                    viewport_height.set(ch);
                }
            });
        }
    });

    let on_tab_keydown = move |ev: ev::KeyboardEvent| match ev.key().as_str() {
        "ArrowLeft" => {
            ev.prevent_default();
            focus_sibling_tab(&ev, -1, None);
        }
        "ArrowRight" => {
            ev.prevent_default();
            focus_sibling_tab(&ev, 1, None);
        }
        "Home" => {
            ev.prevent_default();
            focus_sibling_tab(&ev, 0, Some(false));
        }
        "End" => {
            ev.prevent_default();
            focus_sibling_tab(&ev, 0, Some(true));
        }
        _ => {}
    };

    let on_copy = Callback::new(move |_| {
        let text = filtered.with_untracked(|list| {
            list.iter()
                .map(|l| ansi::strip(&l.text))
                .collect::<Vec<_>>()
                .join("\n")
        });
        if let Some(w) = web_sys::window() {
            let _ = w.navigator().clipboard().write_text(&text);
        }
    });

    let on_clear_click = Callback::new(move |_| {
        on_clear.run(active_tab.get_untracked());
    });

    view! {
        <section class="log-wrap" aria-label="Log">
            <div class="log-bar">
                <div class="tabs" role="tablist" aria-label="Lọc log theo process">
                    <button
                        type="button"
                        role="tab"
                        class=move || if active_tab.get().is_none() { "tab on" } else { "tab" }
                        aria-selected=move || if active_tab.get().is_none() { "true" } else { "false" }
                        tabindex=move || if active_tab.get().is_none() { "0" } else { "-1" }
                        on:click=move |_| active_tab.set(None)
                        on:keydown=on_tab_keydown
                    >
                        "Tất cả"
                    </button>
                    {move || {
                        let procs = project.get().map(|p| p.processes).unwrap_or_default();
                        procs
                            .into_iter()
                            .map(|proc| {
                                let pid = proc.id.clone();
                                let pid_sel = pid.clone();
                                let pid_aria = pid.clone();
                                let pid_ti = pid.clone();
                                let pid_click = pid.clone();
                                view! {
                                    <button
                                        type="button"
                                        role="tab"
                                        class=move || if active_tab.get().as_deref() == Some(&pid_sel) { "tab on" } else { "tab" }
                                        aria-selected=move || if active_tab.get().as_deref() == Some(&pid_aria) { "true" } else { "false" }
                                        tabindex=move || if active_tab.get().as_deref() == Some(&pid_ti) { "0" } else { "-1" }
                                        on:click=move |_| active_tab.set(Some(pid_click.clone()))
                                        on:keydown=on_tab_keydown
                                    >
                                        {proc.name}
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
                <div class="log-tools">
                    <input
                        node_ref=search_ref
                        type="search"
                        class="log-search"
                        placeholder="Tìm log (Ctrl+F)..."
                        aria-label="Tìm trong log"
                        prop:value=move || search_query.get()
                        on:input=move |ev| search_query.set(event_target_value(&ev))
                        on:keydown=move |ev| {
                            if ev.key() == "Escape" {
                                ev.prevent_default();
                                search_query.set(String::new());
                            }
                        }
                    />
                    <button
                        type="button"
                        class=move || if errors_only.get() { "log-err-toggle on" } else { "log-err-toggle" }
                        aria-pressed=move || if errors_only.get() { "true" } else { "false" }
                        on:click=move |_| errors_only.update(|v| *v = !*v)
                    >
                        "Chỉ lỗi"
                    </button>
                    <IconButton icon=IconName::Copy label="Sao chép log" on_click=on_copy />
                    <IconButton icon=IconName::Clear label="Xóa log" on_click=on_clear_click />
                </div>
            </div>

            <div class="log-stage">
                <div
                    node_ref=log_ref
                    class="log mono"
                    role="log"
                    aria-label="Nội dung log"
                    aria-live="off"
                    tabindex="0"
                    on:scroll=move |_| {
                        if let Some(el) = log_ref.get() {
                            let st = el.scroll_top() as f64;
                            let ch = el.client_height() as f64;
                            let sh = el.scroll_height() as f64;
                            scroll_top.set(st);
                            if ch > 0.0 {
                                viewport_height.set(ch);
                            }
                            auto_scroll.set(st + ch >= sh - 24.0);
                        }
                    }
                >
                    {move || {
                        let show_proc = active_tab.get().is_none();
                        let q_lower = search_query.get().trim().to_ascii_lowercase();
                        let st = scroll_top.get();
                        let vh = viewport_height.get();

                        filtered.with(|list| {
                            let total = list.len();
                            if total == 0 {
                                return view! { <div class="log-empty">"Chưa có dòng log nào."</div> }.into_any();
                            }
                            let max_st = (total as f64 * LINE_HEIGHT - vh).max(0.0);
                            let clamped_st = st.min(max_st);
                            let end = (((clamped_st + vh) / LINE_HEIGHT).ceil() as usize + OVERSCAN).min(total);
                            let start = ((clamped_st / LINE_HEIGHT).floor() as usize)
                                .saturating_sub(OVERSCAN)
                                .min(end);
                            let total_px = (total as f64 * LINE_HEIGHT) as usize;
                            let offset_px = (start as f64 * LINE_HEIGHT) as usize;

                            let rows = list[start..end]
                                .iter()
                                .map(|line| {
                                    let ts_str = view::fmt_clock(line.ts);
                                    let proc_str = if show_proc {
                                        Some(line.process_id.clone())
                                    } else {
                                        None
                                    };
                                    let spans = ansi::parse(&line.text);
                                    view! {
                                        <div class="log-line">
                                            <span class="log-t">{ts_str}</span>
                                            {proc_str.map(|p| view! { <span class="log-p">{p}</span> })}
                                            {spans
                                                .into_iter()
                                                .map(|sp| {
                                                    let cls = span_class(&sp);
                                                    let inner = render_highlighted(&sp.text, &q_lower);
                                                    if cls.is_empty() {
                                                        view! { <span>{inner}</span> }.into_any()
                                                    } else {
                                                        view! { <span class=cls>{inner}</span> }.into_any()
                                                    }
                                                })
                                                .collect_view()}
                                        </div>
                                    }
                                })
                                .collect_view();

                            view! {
                                <div class="log-spacer" style=format!("height:{total_px}px")>
                                    <div class="log-window" style=format!("transform:translateY({offset_px}px)")>
                                        {rows}
                                    </div>
                                </div>
                            }
                            .into_any()
                        })
                    }}
                </div>

                <Show when=move || !auto_scroll.get() && filtered.with(|f| !f.is_empty())>
                    <button
                        type="button"
                        class="scroll-end-btn"
                        on:click=move |_| {
                            auto_scroll.set(true);
                            if let Some(el) = log_ref.get() {
                                let sh = el.scroll_height();
                                el.set_scroll_top(sh);
                                scroll_top.set(el.scroll_top() as f64);
                            }
                        }
                    >
                        "Cuộn tới cuối"
                    </button>
                </Show>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stdout_line(text: &str) -> LogLine {
        LogLine {
            project_id: "p".into(),
            process_id: "r".into(),
            ts: 0,
            stream: Stream::Stdout,
            text: text.into(),
        }
    }

    #[test]
    fn error_filter_ignores_zero_errors_and_matches_real_errors() {
        assert!(!is_error_line(
            &stdout_line("Found 0 errors. Watching for file changes."),
            "Found 0 errors. Watching for file changes."
        ));
        assert!(!is_error_line(
            &stdout_line("0 errors, 0 warnings"),
            "0 errors, 0 warnings"
        ));
        assert!(!is_error_line(
            &stdout_line("no errors found"),
            "no errors found"
        ));

        assert!(is_error_line(
            &stdout_line("Error: EADDRINUSE"),
            "Error: EADDRINUSE"
        ));
        assert!(is_error_line(
            &stdout_line("TypeError: undefined is not a function"),
            "TypeError: undefined is not a function"
        ));
        assert!(is_error_line(
            &stdout_line("npm ERR! code 1"),
            "npm ERR! code 1"
        ));
        assert!(is_error_line(
            &stdout_line("FATAL: database down"),
            "FATAL: database down"
        ));
        assert!(is_error_line(
            &stdout_line("panic: runtime error"),
            "panic: runtime error"
        ));

        let stderr_line = LogLine {
            stream: Stream::Stderr,
            ..stdout_line("Found 0 errors")
        };
        assert!(is_error_line(&stderr_line, "Found 0 errors"));
    }
}
