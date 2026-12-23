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
) -> impl IntoView {
    let confirm_label =
        confirm_label.unwrap_or_else(|| Signal::derive(move || tr!("admin-delete")));
    view! {
        <Show when=move || open.get()>
            <div class="admin-delete-backdrop" attr:data-testid=popup_test_id>
                <section
                    class="admin-delete-dialog"
                    data-testid=dialog_test_id
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get()
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" && !pending.get() {
                            open.set(false);
                        }
                    }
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
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                data-testid=cancel_test_id
                                on:click=move |_| open.set(false)
                                disabled=move || pending.get()
                                autofocus
                            >
                                {move || tr!("admin-cancel")}
                            </button>
                        </div>
                    </div>
                </section>
            </div>
        </Show>
    }
}
