//! Inline SVG icons and the icon-only button used everywhere.
//!
//! Owner: T5 (draws the SVGs from `docs/design/gate-sketch.html`). The enum and
//! both component signatures are contract: other workers use them unchanged.

use leptos::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconName {
    Play,
    Stop,
    Restart,
    Web,
    Folder,
    Edit,
    Add,
    Delete,
    Log,
    Search,
    Copy,
    Clear,
    Close,
    /// Status: running or starting.
    Running,
    /// Status: failed.
    Error,
    /// Status: stopped or done.
    Stopped,
    /// Status: port busy, or any unseen change.
    Warn,
}

/// A decorative 18×18 icon (`aria-hidden`); meaning comes from nearby text or the button label.
#[component]
pub fn Icon(name: IconName, #[prop(optional)] class: &'static str) -> impl IntoView {
    let fill = match name {
        IconName::Play | IconName::Stop => "currentColor",
        _ => "none",
    };
    let cls = if class.is_empty() {
        "i".to_string()
    } else {
        format!("i {class}")
    };

    let shapes = match name {
        IconName::Play => view! {
            <polygon points="6 3 20 12 6 21 6 3" />
        }
        .into_any(),
        IconName::Stop => view! {
            <rect x="5" y="5" width="14" height="14" rx="2" />
        }
        .into_any(),
        IconName::Restart => view! {
            <path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" />
            <path d="M21 3v5h-5" />
        }
        .into_any(),
        IconName::Web => view! {
            <circle cx="12" cy="12" r="10" />
            <path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" />
            <path d="M2 12h20" />
        }
        .into_any(),
        IconName::Folder => view! {
            <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
        }
        .into_any(),
        IconName::Edit => view! {
            <path d="M12 20h9" />
            <path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z" />
        }
        .into_any(),
        IconName::Add => view! {
            <path d="M5 12h14" />
            <path d="M12 5v14" />
        }
        .into_any(),
        IconName::Delete => view! {
            <path d="M3 6h18" />
            <path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" />
            <path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" />
            <line x1="10" y1="11" x2="10" y2="17" />
            <line x1="14" y1="11" x2="14" y2="17" />
        }
        .into_any(),
        IconName::Log => view! {
            <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z" />
            <path d="M14 2v6h6" />
            <path d="M8 13h8" />
            <path d="M8 17h6" />
        }
        .into_any(),
        IconName::Search => view! {
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
        }
        .into_any(),
        IconName::Copy => view! {
            <rect width="14" height="14" x="8" y="8" rx="2" ry="2" />
            <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
        }
        .into_any(),
        IconName::Clear => view! {
            <path d="M20 5H9l-7 7 7 7h11a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2Z" />
            <line x1="18" y1="9" x2="12" y2="15" />
            <line x1="12" y1="9" x2="18" y2="15" />
        }
        .into_any(),
        IconName::Close => view! {
            <path d="M18 6 6 18" />
            <path d="m6 6 12 12" />
        }
        .into_any(),
        IconName::Running => view! {
            <circle cx="12" cy="12" r="10" />
            <path d="m9 12 2 2 4-4" />
        }
        .into_any(),
        IconName::Error => view! {
            <circle cx="12" cy="12" r="10" />
            <line x1="15" y1="9" x2="9" y2="15" />
            <line x1="9" y1="9" x2="15" y2="15" />
        }
        .into_any(),
        IconName::Stopped => view! {
            <circle cx="12" cy="12" r="10" />
            <line x1="9" y1="12" x2="15" y2="12" />
        }
        .into_any(),
        IconName::Warn => view! {
            <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" />
            <path d="M12 9v4" />
            <path d="M12 17h.01" />
        }
        .into_any(),
    };

    view! {
        <span class=cls aria-hidden="true">
            <svg
                viewBox="0 0 24 24"
                fill=fill
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
            >
                {shapes}
            </svg>
        </span>
    }
}

/// An icon-only button: `label` is both the tooltip and the `aria-label`.
/// `primary` gives the light "go" style. `shortcut` is appended to the tooltip.
#[component]
pub fn IconButton(
    icon: IconName,
    #[prop(into)] label: String,
    on_click: Callback<()>,
    #[prop(optional)] primary: bool,
    #[prop(optional)] danger: bool,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional)] shortcut: Option<&'static str>,
) -> impl IntoView {
    let title = match shortcut {
        Some(k) => format!("{label} ({k})"),
        None => label.clone(),
    };
    let cls = match (primary, danger) {
        (true, _) => "ib go",
        (false, true) => "ib danger",
        (false, false) => "ib",
    };
    view! {
        <button
            type="button"
            class=cls
            aria-label=label
            title=title
            disabled=move || disabled.get()
            on:click=move |_| on_click.run(())
        >
            <Icon name=icon />
        </button>
    }
}
