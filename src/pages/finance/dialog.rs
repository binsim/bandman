use super::expense_form::ExpenseFormLoader;
use crate::components::dismissible::DismissibleLayer;
use crate::components::layout::PopupModal;
use crate::models::Member;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn FinanceAddDialog(current_member: Member) -> impl IntoView {
    let current_member = StoredValue::new(current_member);
    let open = RwSignal::new(false);
    let close = Callback::new(move |_| open.set(false));
    let panel_ref = NodeRef::<leptos::html::Section>::new();

    view! {
        <button
            class="btn btn-primary btn-sm finance-list-add"
            type="button"
            data-testid="finance-add-expense"
            aria-label=move || tr!("finance-add-expense")
            aria-haspopup="dialog"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| open.set(true)
        >
            "+"
        </button>
        <DismissibleLayer open=open.into() on_close=close panel_ref>
            <PopupModal data_testid="finance-add-dialog">
                <section
                    class="finance-dialog finance-dialog-form popup-modal-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("finance-add-expense")
                    node_ref=panel_ref
                >
                    <header class="finance-dialog-header">
                        <h2>{move || tr!("finance-add-expense")}</h2>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-label=move || tr!("wishlist-close-dialog")
                            data-testid="finance-dialog-close"
                            on:click=move |_| close.run(())
                        >
                            "×"
                        </button>
                    </header>
                    <ExpenseFormLoader expense_id=None current_member=current_member.get_value()/>
                </section>
            </PopupModal>
        </DismissibleLayer>
    }
}
