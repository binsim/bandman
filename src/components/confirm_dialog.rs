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
) -> impl IntoView {
    view! {
        <Show when=move || open.get()>
            <div class="admin-delete-backdrop">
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
                        <div class="admin-delete-dialog-actions">
                            <button
                                class="btn btn-ghost btn-danger btn-sm"
                                type="button"
                                data-testid=confirm_test_id
                                on:click=move |_| on_confirm.run(())
                                disabled=move || pending.get()
                            >
                                {move || tr!("admin-delete")}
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
