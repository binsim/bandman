use super::expense_form::ExpenseFormLoader;
use super::gig_form::GigFormLoader;
use crate::components::dismissible::DismissibleLayer;
use crate::components::layout::PopupModal;
use crate::models::Member;
use leptos::prelude::*;
use leptos_fluent::tr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FinanceAddKind {
    Gig,
    Expense,
}

#[component]
pub fn FinanceAddDialog(kind: FinanceAddKind, current_member: Member) -> impl IntoView {
    let current_member = StoredValue::new(current_member);
    let open = RwSignal::new(false);
    let close = Callback::new(move |_| open.set(false));
    let panel_ref = NodeRef::<leptos::html::Section>::new();
    let test_id = match kind {
        FinanceAddKind::Gig => "finance-add-gig",
        FinanceAddKind::Expense => "finance-add-expense",
    };

    view! {
        <button
            class="btn btn-primary btn-sm finance-list-add"
            type="button"
            data-testid=test_id
            aria-label=move || add_label(kind)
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
                    aria-label=move || add_label(kind)
                    node_ref=panel_ref
                >
                    <header class="finance-dialog-header">
                        <h2>{move || add_label(kind)}</h2>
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
                    {match kind {
                        FinanceAddKind::Gig => view! { <GigFormLoader gig_id=None/> }.into_any(),
                        FinanceAddKind::Expense => view! {
                            <ExpenseFormLoader expense_id=None current_member=current_member.get_value()/>
                        }.into_any(),
                    }}
                </section>
            </PopupModal>
        </DismissibleLayer>
    }
}

fn add_label(kind: FinanceAddKind) -> String {
    match kind {
        FinanceAddKind::Gig => tr!("finance-add-gig"),
        FinanceAddKind::Expense => tr!("finance-add-expense"),
    }
}
