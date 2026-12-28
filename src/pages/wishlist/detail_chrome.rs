use leptos::prelude::*;
use leptos_fluent::tr;

pub(super) fn member_initial(name: &str) -> String {
    name.chars()
        .next()
        .unwrap_or('B')
        .to_uppercase()
        .to_string()
}

#[component]
pub(super) fn WishlistDiscussionPanel(initial: String) -> impl IntoView {
    view! {
        <div class="wishlist-issue-timeline-row">
            <span class="wishlist-issue-avatar wishlist-issue-timeline-avatar" aria-hidden="true">
                {initial}
            </span>
            <section class="wishlist-issue-comment wishlist-discussion-panel" data-testid="wishlist-discussion-panel">
                <header class="wishlist-issue-comment-header">
                    <strong>{move || tr!("wishlist-discussion-title")}</strong>
                </header>
                <div class="wishlist-issue-comment-body">
                    <p class="muted">{move || tr!("wishlist-discussion-unavailable")}</p>
                </div>
            </section>
        </div>
    }
}

#[component]
pub(super) fn WishlistPdfPanel() -> impl IntoView {
    view! {
        <section class="wishlist-issue-sidebar-section wishlist-pdf-panel" data-testid="wishlist-pdf-panel">
            <header>
                <h2>{move || tr!("wishlist-pdf-title")}</h2>
            </header>
            <p class="muted">{move || tr!("wishlist-pdf-unavailable")}</p>
        </section>
    }
}

/// Button with confirmation that moves a song or a whole medley into the program.
#[component]
pub(super) fn MoveToProgramButton(
    name: Signal<String>,
    is_medley: bool,
    on_confirm: Callback<()>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let confirming = RwSignal::new(false);
    view! {
        <section class="wishlist-issue-sidebar-section wishlist-program-panel">
            <button
                class="btn btn-primary btn-sm wishlist-program-button"
                type="button"
                data-testid="wishlist-move-to-program"
                disabled=move || pending.get()
                on:click=move |_| {
                    error.set(None);
                    confirming.set(true);
                }
            >
                {move || tr!("wishlist-move-to-program")}
            </button>
        </section>
        <crate::components::confirm_dialog::ConfirmDeleteDialog
            open=confirming
            pending
            title=Signal::derive(move || tr!("wishlist-move-to-program-title").to_string())
            message=Signal::derive(move || {
                if is_medley {
                    tr!("wishlist-move-medley-to-program-confirm", {"name" => name.get()})
                } else {
                    tr!("wishlist-move-to-program-confirm", {"name" => name.get()})
                }
                .to_string()
            })
            confirm_label=Signal::derive(move || tr!("wishlist-move-to-program").to_string())
            confirm_test_id="wishlist-confirm-move-to-program"
            cancel_test_id="wishlist-cancel-move-to-program"
            error=Signal::derive(move || error.get())
            on_confirm
            popup_test_id="wishlist-move-to-program-confirmation"
            dialog_test_id="wishlist-move-to-program-dialog"
        />
    }
}
