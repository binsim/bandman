use crate::components::layout::PopupModal;
use leptos::prelude::*;
use leptos_fluent::tr;

pub(crate) fn member_initial(name: &str) -> String {
    name.chars()
        .next()
        .unwrap_or('B')
        .to_uppercase()
        .to_string()
}

#[component]
pub(crate) fn WishlistDiscussionPanel(initial: String) -> impl IntoView {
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
pub(crate) fn WishlistPdfPanel() -> impl IntoView {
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
        <Show when=move || confirming.get()>
            <ConfirmDeleteDialog
                popup_test_id="wishlist-move-to-program-confirmation"
                dialog_test_id="wishlist-move-to-program-dialog"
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
                pending=pending.into()
                error=error.into()
                on_confirm=on_confirm
                on_cancel=Callback::new(move |_| confirming.set(false))
            />
        </Show>
    }
}

#[component]
pub(crate) fn ConfirmDeleteDialog(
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
    #[prop(optional)] extra_label: Option<Signal<String>>,
    #[prop(optional)] extra_test_id: Option<&'static str>,
    #[prop(optional)] on_extra: Option<Callback<()>>,
) -> impl IntoView {
    let dialog_ref = NodeRef::<leptos::html::Section>::new();
    Effect::new(move |_| {
        if let Some(dialog) = dialog_ref.get() {
            focus_dialog(&dialog);
        }
    });
    crate::components::dismissible::listen_dismiss(
        Signal::derive(|| true),
        dialog_ref,
        Callback::new(|_| {}),
        on_cancel,
        None,
        pending,
    );
    view! {
        <PopupModal data_testid=popup_test_id>
            <div class="admin-delete-backdrop" data-testid=dialog_test_id>
                <section
                    class="admin-delete-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get()
                    node_ref=dialog_ref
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
                            {extra_label.zip(extra_test_id).zip(on_extra).map(|((label, test_id), on_extra)| {
                                view! {
                                    <button
                                        class="btn btn-primary btn-sm"
                                        type="button"
                                        data-testid=test_id
                                        on:click=move |_| on_extra.run(())
                                        disabled=move || pending.get()
                                    >
                                        {move || label.get()}
                                    </button>
                                }
                            })}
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

#[cfg(feature = "hydrate")]
fn focus_dialog(dialog: &web_sys::HtmlElement) {
    use wasm_bindgen::JsCast;
    if let Ok(Some(button)) = dialog.query_selector("button")
        && let Ok(button) = button.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = button.focus();
    }
}

#[cfg(not(feature = "hydrate"))]
fn focus_dialog<T>(_dialog: &T) {}
