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
    view! { <span class=format!("i {class}") aria-hidden="true">{format!("{name:?}")}</span> }
}

/// An icon-only button: `label` is both the tooltip and the `aria-label`.
/// `primary` gives the light "go" style. `shortcut` is appended to the tooltip.
#[component]
pub fn IconButton(
    icon: IconName,
    #[prop(into)] label: String,
    on_click: Callback<()>,
    #[prop(optional)] primary: bool,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional)] shortcut: Option<&'static str>,
) -> impl IntoView {
    let title = match shortcut {
        Some(k) => format!("{label} ({k})"),
        None => label.clone(),
    };
    view! {
        <button
            type="button"
            class=if primary { "ib go" } else { "ib" }
            aria-label=label
            title=title
            disabled=move || disabled.get()
            on:click=move |_| on_click.run(())
        >
            <Icon name=icon />
        </button>
    }
}
