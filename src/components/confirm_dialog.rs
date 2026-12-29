use crate::components::layout::PopupModal;
use leptos::ev;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn ConfirmDeleteDialog(
    open: RwSignal<bool>,
    pending: RwSignal<bool>,
    title: Signal<String>,
    message: Signal<String>,
    on_confirm: Callback<()>,
    dialog_test_id: &'static str,
    confirm_test_id: &'static str,
    cancel_test_id: &'static str,
    #[prop(optional)] confirm_label: Option<Signal<String>>,
    #[prop(optional)] error: Option<Signal<Option<String>>>,
    #[prop(optional)] popup_test_id: Option<&'static str>,
    #[prop(optional)] extra_label: Option<Signal<String>>,
    #[prop(optional)] extra_test_id: Option<&'static str>,
    #[prop(optional)] on_extra: Option<Callback<()>>,
    #[prop(optional)] on_cancel: Option<Callback<()>>,
) -> impl IntoView {
    let confirm_label =
        confirm_label.unwrap_or_else(|| Signal::derive(move || tr!("admin-delete")));
    let popup_test_id = popup_test_id.unwrap_or("confirm-dialog");
    let cancel = move || {
        if pending.get() {
            return;
        }
        open.set(false);
        if let Some(on_cancel) = on_cancel {
            on_cancel.run(());
        }
    };
    let listener = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" && open.get() {
            cancel();
        }
    });
    on_cleanup(move || listener.remove());

    view! {
        <Show when=move || open.get()>
            <PopupModal data_testid=popup_test_id>
                <div class="admin-delete-backdrop">
                    <section
                        class="admin-delete-dialog"
                        data-testid=dialog_test_id
                        role="dialog"
                        aria-modal="true"
                        aria-label=move || title.get()
                    >
                        <div class="admin-delete-dialog-content">
                            <h2>{move || title.get()}</h2>
                            <p>{move || message.get()}</p>
                            <Show when=move || error.is_some_and(|error| error.get().is_some())>
                                <p class="form-error" role="alert">
                                    {move || error.and_then(|error| error.get()).unwrap_or_default()}
                                </p>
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
                                    on:click=move |_| cancel()
                                    disabled=move || pending.get()
                                    autofocus
                                >
                                    {move || tr!("admin-cancel")}
                                </button>
                            </div>
                        </div>
                    </section>
                </div>
            </PopupModal>
        </Show>
    }
}
