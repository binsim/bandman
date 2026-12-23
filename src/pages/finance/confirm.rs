use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn FinanceDeleteDialog(
    open: RwSignal<bool>,
    pending: RwSignal<bool>,
    title: Signal<String>,
    message: Signal<String>,
    on_confirm: Callback<()>,
) -> impl IntoView {
    view! {
        <Show when=move || open.get()>
            <div class="admin-delete-backdrop">
                <section
                    class="admin-delete-dialog"
                    data-testid="finance-delete-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get()
                >
                    <div class="admin-delete-dialog-content">
                        <h2>{move || title.get()}</h2>
                        <p>{move || message.get()}</p>
                        <div class="admin-delete-dialog-actions">
                            <button
                                class="btn btn-ghost btn-danger btn-sm"
                                type="button"
                                data-testid="finance-confirm-delete"
                                on:click=move |_| on_confirm.run(())
                                disabled=move || pending.get()
                            >
                                {move || tr!("finance-delete")}
                            </button>
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                data-testid="finance-cancel-delete"
                                on:click=move |_| open.set(false)
                                disabled=move || pending.get()
                            >
                                {move || tr!("finance-cancel")}
                            </button>
                        </div>
                    </div>
                </section>
            </div>
        </Show>
    }
}
