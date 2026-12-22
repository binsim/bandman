use crate::components::layout::PopupModal;
use leptos::{ev, prelude::*};
use leptos_fluent::tr;

#[component]
pub(super) fn WishlistAddDialog(
    open: RwSignal<bool>,
    on_close: Callback<()>,
    title: String,
    test_id: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    let title = StoredValue::new(title);
    let children = StoredValue::new(children);
    let escape_listener = window_event_listener(ev::keydown, move |event: ev::KeyboardEvent| {
        if event.key() == "Escape" && open.get() {
            on_close.run(());
        }
    });
    on_cleanup(move || escape_listener.remove());

    view! {
        <Show when=move || open.get()>
            <button
                class="wishlist-add-dialog-backdrop"
                type="button"
                aria-label=move || tr!("wishlist-close-dialog")
                on:click=move |_| on_close.run(())
            ></button>
            <PopupModal data_testid=test_id>
                <section
                    class="wishlist-add-dialog popup-modal-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get_value()
                    data-testid=format!("{test_id}-panel")
                >
                    <header class="wishlist-add-dialog-header">
                        <h2>{move || title.get_value()}</h2>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-label=move || tr!("wishlist-close-dialog")
                            on:click=move |_| on_close.run(())
                            data-testid="wishlist-add-dialog-close"
                        >
                            "×"
                        </button>
                    </header>
                    {children.with_value(|children| children())}
                </section>
            </PopupModal>
        </Show>
    }
}
