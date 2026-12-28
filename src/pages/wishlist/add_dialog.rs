use crate::components::{dismissible::DismissibleLayer, layout::PopupModal};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(crate) fn WishlistAddDialog(
    #[prop(into)] open: Signal<bool>,
    on_close: Callback<()>,
    title: String,
    test_id: &'static str,
    #[prop(optional)] close_test_id: Option<&'static str>,
    #[prop(optional)] panel_class: Option<&'static str>,
    children: ChildrenFn,
) -> impl IntoView {
    let title = StoredValue::new(title);
    let children = StoredValue::new(children);
    let close_test_id = close_test_id.unwrap_or("wishlist-add-dialog-close");
    let panel_class = StoredValue::new(
        panel_class
            .map(|class| format!("wishlist-add-dialog popup-modal-panel {class}"))
            .unwrap_or_else(|| "wishlist-add-dialog popup-modal-panel".to_string()),
    );
    let panel_ref = NodeRef::<leptos::html::Section>::new();

    view! {
        <DismissibleLayer
            open
            on_close
            panel_ref
            trigger_selector="[role='dialog'], .wishlist-metadata-backdrop"
        >
            <PopupModal data_testid=test_id>
                <section
                    class=move || panel_class.get_value()
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get_value()
                    data-testid=format!("{test_id}-panel")
                    node_ref=panel_ref
                >
                    <header class="wishlist-add-dialog-header">
                        <h2>{move || title.get_value()}</h2>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-label=move || tr!("wishlist-close-dialog")
                            on:click=move |_| on_close.run(())
                            data-testid=close_test_id
                        >
                            "×"
                        </button>
                    </header>
                    {children.with_value(|children| children())}
                </section>
            </PopupModal>
        </DismissibleLayer>
    }
}
