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
use std::collections::VecDeque;
use wasm_bindgen::JsCast;

const LINE_HEIGHT: f64 = 22.0;
const OVERSCAN: usize = 15;

#[derive(Clone, Copy)]
pub struct FormOpen(pub Signal<bool>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct LogEntry {
    seq: u64,
    arrived_ms: u64,
    line: LogLine,
}

fn current_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ProcBuffer {
    id: String,
    lines: VecDeque<LogEntry>,
}

/// Per-process ring buffers (`VecDeque`, capped at `MAX_LOG_LINES` each) with a
/// monotonic sequence number so "Tất cả" can merge processes in arrival order,
/// plus a `version` counter so reactive memos notice evictions at full capacity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogBuffers {
    procs: Vec<ProcBuffer>,
    next_seq: u64,
    version: u64,
}

impl LogBuffers {
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn push(&mut self, line: LogLine, max_per_proc: usize) {
        self.push_with_arrived(line, max_per_proc, current_ms());
    }

    fn push_with_arrived(&mut self, line: LogLine, max_per_proc: usize, arrived_ms: u64) {
        if max_per_proc == 0 {
            return;
        }
        self.version = self.version.wrapping_add(1);
        let seq = self.next_seq;
        self.next_seq += 1;
        if let Some(pb) = self.procs.iter_mut().find(|p| p.id == line.process_id) {
            if pb.lines.len() >= max_per_proc {
                pb.lines.pop_front();
            }
            pb.lines.push_back(LogEntry {
                seq,
                arrived_ms,
                line,
            });
        } else {
            let id = line.process_id.clone();
            let mut lines = VecDeque::new();
            lines.push_back(LogEntry {
                seq,
                arrived_ms,
                line,
            });
            self.procs.push(ProcBuffer { id, lines });
        }
    }

    pub fn extend_backlog(&mut self, backlog: Vec<LogLine>, max_per_proc: usize) {
        if self.procs.is_empty() {
            for line in backlog {
                self.push_with_arrived(line, max_per_proc, 0);
            }
            return;
        }
        let mut tail: Vec<LogEntry> = self
            .procs
            .drain(..)
            .flat_map(|pb| pb.lines.into_iter())
            .collect();
        tail.sort_by_key(|e| e.seq);
        self.next_seq = 0;
        for line in backlog {
            self.push_with_arrived(line, max_per_proc, 0);
        }
        for entry in tail {
            self.push_with_arrived(entry.line, max_per_proc, entry.arrived_ms);
        }
        if max_per_proc > 0 {
            self.version = self.version.wrapping_add(1);
        }
    }

    pub fn clear(&mut self, proc_id: Option<&str>) {
        if let Some(pid) = proc_id {
            self.procs.retain(|p| p.id != pid);
        } else {
            self.procs.clear();
            self.next_seq = 0;
        }
        self.version = self.version.wrapping_add(1);
    }

    fn get_entry(&self, proc_idx: usize, line_idx: usize) -> Option<&LogEntry> {
        self.procs.get(proc_idx)?.lines.get(line_idx)
    }

    pub fn get(&self, proc_idx: usize, line_idx: usize) -> Option<&LogLine> {
        self.get_entry(proc_idx, line_idx).map(|e| &e.line)
    }

    pub fn filter_indices(
        &self,
        tab: Option<&str>,
        err_only: bool,
        query_lower: &str,
    ) -> Vec<(usize, usize)> {
        if let Some(pid) = tab {
            let Some(p_idx) = self.procs.iter().position(|p| p.id == pid) else {
                return Vec::new();
            };
            let pb = &self.procs[p_idx];
            return pb
                .lines
                .iter()
                .enumerate()
                .filter(|(_, e)| line_matches(&e.line, err_only, query_lower))
                .map(|(l_idx, _)| (p_idx, l_idx))
                .collect();
        }

        if self.procs.len() <= 1 {
            return self
                .procs
                .first()
                .map(|pb| {
                    pb.lines
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| line_matches(&e.line, err_only, query_lower))
                        .map(|(l_idx, _)| (0, l_idx))
                        .collect()
                })
                .unwrap_or_default();
        }

        let total: usize = self.procs.iter().map(|p| p.lines.len()).sum();
        let mut out = Vec::with_capacity(total);
        let mut cursors = vec![0usize; self.procs.len()];
        loop {
            let mut best: Option<(usize, u64)> = None;
            for (p_idx, pb) in self.procs.iter().enumerate() {
                if let Some(entry) = pb.lines.get(cursors[p_idx])
                    && best.is_none_or(|(_, seq)| entry.seq < seq)
                {
                    best = Some((p_idx, entry.seq));
                }
            }
            let Some((p_idx, _)) = best else {
                break;
            };
            let l_idx = cursors[p_idx];
            cursors[p_idx] += 1;
            if line_matches(&self.procs[p_idx].lines[l_idx].line, err_only, query_lower) {
                out.push((p_idx, l_idx));
            }
        }
        out
    }
}

fn filtered_value(
    bufs: &LogBuffers,
    tab: Option<&str>,
    err_only: bool,
    query_lower: &str,
) -> (u64, Vec<(usize, usize)>) {
    (
        bufs.version(),
        bufs.filter_indices(tab, err_only, query_lower),
    )
}

fn line_matches(line: &LogLine, err_only: bool, query_lower: &str) -> bool {
    if !err_only && query_lower.is_empty() {
        return true;
    }
    let stripped = ansi::strip(&line.text);
    if err_only && !is_error_line(line, &stripped) {
        return false;
    }
    if !query_lower.is_empty() && !stripped.to_ascii_lowercase().contains(query_lower) {
        return false;
    }
    true
}

fn next_auto_scroll(prev_auto: bool, st: f64, prev_st: f64, ch: f64, sh: f64) -> bool {
    if st + ch >= sh - 24.0 {
        true
    } else if st < prev_st {
        false
    } else {
        prev_auto
    }
}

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
    lines: Signal<LogBuffers>,
    on_clear: Callback<Option<String>>,
) -> impl IntoView {
    let active_tab = RwSignal::new(None::<String>);
    let search_query = RwSignal::new(String::new());
    let errors_only = RwSignal::new(false);
    let auto_scroll = RwSignal::new(true);
    let scroll_top = RwSignal::new(0.0_f64);
    let prev_scroll_top = StoredValue::new(0.0_f64);
    let viewport_height = RwSignal::new(500.0_f64);
    let form_open = use_context::<FormOpen>();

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

    // Global Ctrl+F focuses the log search input (unless the project form is open).
    let handle = window_event_listener(ev::keydown, move |ev| {
        if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("f") {
            if form_open.is_some_and(|FormOpen(open)| open.get_untracked()) {
                return;
            }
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
        lines.with(|bufs| filtered_value(bufs, tab.as_deref(), err_only, &q))
    });

    // Keep pinned to the bottom when auto_scroll is active.
    Effect::new(move |_| {
        let _state = filtered.with(|(ver, f)| (*ver, f.len()));
        if auto_scroll.get()
            && let Some(el) = log_ref.get()
        {
            request_animation_frame(move || {
                if !auto_scroll.get_untracked() {
                    return;
                }
                let sh = el.scroll_height();
                el.set_scroll_top(sh);
                let new_st = el.scroll_top() as f64;
                prev_scroll_top.set_value(new_st);
                scroll_top.set(new_st);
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
        let text = filtered.with_untracked(|(_, indices)| {
            lines.with_untracked(|bufs| {
                indices
                    .iter()
                    .filter_map(|&(p_idx, l_idx)| bufs.get(p_idx, l_idx))
                    .map(|l| ansi::strip(&l.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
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
                            let prev_st = prev_scroll_top.get_value();
                            prev_scroll_top.set_value(st);
                            scroll_top.set(st);
                            if ch > 0.0 {
                                viewport_height.set(ch);
                            }
                            let next = next_auto_scroll(auto_scroll.get_untracked(), st, prev_st, ch, sh);
                            if next != auto_scroll.get_untracked() {
                                auto_scroll.set(next);
                            }
                        }
                    }
                >
                    {move || {
                        let show_proc = active_tab.get().is_none();
                        let q_lower = search_query.get().trim().to_ascii_lowercase();
                        let st = scroll_top.get();
                        let vh = viewport_height.get();

                        filtered.with(|(_, indices)| {
                            let total = indices.len();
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

                            let render_now = current_ms();
                            let rows = lines.with_untracked(|bufs| {
                                indices[start..end]
                                    .iter()
                                    .filter_map(|&(p_idx, l_idx)| bufs.get_entry(p_idx, l_idx))
                                    .map(|entry| {
                                        let line = &entry.line;
                                        // Rows are rebuilt on every render; a negative delay makes a
                                        // rebuilt row continue its fade instead of replaying it.
                                        let age = render_now.saturating_sub(entry.arrived_ms);
                                        let is_new = entry.arrived_ms > 0 && age < 1200;
                                        let line_cls = if is_new { "log-line new" } else { "log-line" };
                                        let fade_style = is_new.then(|| format!("animation-delay:-{age}ms"));
                                        let ts_str = view::fmt_clock(line.ts);
                                        let proc_str = if show_proc {
                                            Some(line.process_id.clone())
                                        } else {
                                            None
                                        };
                                        let spans = ansi::parse(&line.text);
                                        view! {
                                            <div class=line_cls style=fade_style>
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
                                    .collect_view()
                            });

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

                <Show when=move || !auto_scroll.get() && filtered.with(|(_, f)| !f.is_empty())>
                    <button
                        type="button"
                        class="scroll-end-btn"
                        on:click=move |_| {
                            auto_scroll.set(true);
                            if let Some(el) = log_ref.get() {
                                let sh = el.scroll_height();
                                el.set_scroll_top(sh);
                                let new_st = el.scroll_top() as f64;
                                prev_scroll_top.set_value(new_st);
                                scroll_top.set(new_st);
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

    #[test]
    fn auto_scroll_only_disables_when_scrolled_up() {
        assert!(next_auto_scroll(true, 500.0, 500.0, 300.0, 900.0));
        assert!(!next_auto_scroll(true, 450.0, 500.0, 300.0, 900.0));
        assert!(!next_auto_scroll(false, 480.0, 450.0, 300.0, 900.0));
        assert!(next_auto_scroll(false, 580.0, 480.0, 300.0, 900.0));
    }

    #[test]
    fn log_buffers_cap_per_process_and_merge_in_order() {
        let mut bufs = LogBuffers::default();
        for i in 0..5 {
            bufs.push(
                LogLine {
                    project_id: "p".into(),
                    process_id: "a".into(),
                    ts: i,
                    stream: Stream::Stdout,
                    text: format!("a-{i}"),
                },
                3,
            );
            bufs.push(
                LogLine {
                    project_id: "p".into(),
                    process_id: "b".into(),
                    ts: i,
                    stream: Stream::Stdout,
                    text: format!("b-{i}"),
                },
                3,
            );
        }
        let all = bufs.filter_indices(None, false, "");
        let texts: Vec<&str> = all
            .iter()
            .filter_map(|&(p, l)| bufs.get(p, l))
            .map(|l| l.text.as_str())
            .collect();
        assert_eq!(texts, vec!["a-2", "b-2", "a-3", "b-3", "a-4", "b-4"]);

        let only_b = bufs.filter_indices(Some("b"), false, "b-3");
        assert_eq!(only_b.len(), 1);
        assert_eq!(bufs.get(only_b[0].0, only_b[0].1).unwrap().text, "b-3");
    }

    #[test]
    fn filtered_value_changes_on_push_past_cap() {
        const CAP: usize = 5000;
        let mut bufs = LogBuffers::default();
        for i in 0..CAP {
            bufs.push(stdout_line(&format!("a{i}")), CAP);
        }

        let mut prev_all = filtered_value(&bufs, None, false, "");
        let mut prev_tab = filtered_value(&bufs, Some("r"), false, "");
        assert_eq!(prev_all.1.len(), CAP);
        assert_eq!(prev_tab.1.len(), CAP);

        for i in 0..=5 {
            let text = format!("b{i}");
            bufs.push(stdout_line(&text), CAP);

            let next_all = filtered_value(&bufs, None, false, "");
            let next_tab = filtered_value(&bufs, Some("r"), false, "");

            assert_eq!(next_all.1.len(), CAP);
            assert_eq!(next_tab.1.len(), CAP);
            assert_eq!(next_all.1, prev_all.1);
            assert_ne!(next_all, prev_all);
            assert_ne!(next_tab, prev_tab);

            let &(p_idx, l_idx) = next_all.1.last().unwrap();
            assert_eq!(bufs.get(p_idx, l_idx).unwrap().text, text);

            prev_all = next_all;
            prev_tab = next_tab;
        }

        bufs.extend_backlog(vec![stdout_line("backlog")], CAP);
        let after_backlog = filtered_value(&bufs, None, false, "");
        assert_ne!(after_backlog, prev_all);

        bufs.clear(Some("r"));
        let after_clear = filtered_value(&bufs, None, false, "");
        assert_ne!(after_clear, after_backlog);
        assert!(after_clear.1.is_empty());
    }
}
