use crate::components::layout::PopupModal;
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

#[component]
pub(super) fn ConfirmDeleteDialog(
    popup_test_id: &'static str,
    dialog_test_id: &'static str,
    title: Signal<String>,
    message: Signal<String>,
    confirm_label: Signal<String>,
    confirm_test_id: &'static str,
    cancel_test_id: &'static str,
    pending: Signal<bool>,
    error: Signal<Option<String>>,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    view! {
        <PopupModal data_testid=popup_test_id>
            <div class="admin-delete-backdrop" data-testid=dialog_test_id>
                <section
                    class="admin-delete-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get()
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" && !pending.get() {
                            on_cancel.run(());
                        }
                    }
                >
                    <div class="admin-delete-dialog-content">
                        <h2>{move || title.get()}</h2>
                        <p>{move || message.get()}</p>
                        <Show when=move || error.get().is_some()>
                            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                        </Show>
                        <div class="admin-delete-dialog-actions">
                            <button
                                class="btn btn-ghost btn-danger btn-sm"
                                type="button"
                                data-testid=confirm_test_id
                                on:click=move |_| on_confirm.run(())
                                disabled=move || pending.get()
                            >
                                {move || confirm_label.get()}
                            </button>
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                data-testid=cancel_test_id
                                on:click=move |_| on_cancel.run(())
                                disabled=move || pending.get()
                            >
                                {move || tr!("admin-cancel")}
                            </button>
                        </div>
                    </div>
                </section>
            </div>
        </PopupModal>
    }
}
