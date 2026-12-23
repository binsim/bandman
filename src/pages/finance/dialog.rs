use super::expense_form::ExpenseFormLoader;
use super::gig_form::GigFormLoader;
use crate::components::layout::PopupModal;
use crate::models::Member;
use leptos::{ev, prelude::*};
use leptos_fluent::tr;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddStep {
    Choose,
    Gig,
    Expense,
}

#[component]
pub fn FinanceAddDialog(current_member: Member) -> impl IntoView {
    let current_member = StoredValue::new(current_member);
    let open = RwSignal::new(false);
    let step = RwSignal::new(AddStep::Choose);
    let close = Callback::new(move |_| {
        open.set(false);
        step.set(AddStep::Choose);
    });
    let escape_listener = window_event_listener(ev::keydown, move |event: ev::KeyboardEvent| {
        if event.key() == "Escape" && open.get() {
            close.run(());
        }
    });
    on_cleanup(move || escape_listener.remove());

    view! {
        <button
            class="btn btn-primary"
            type="button"
            data-testid="finance-add"
            aria-haspopup="dialog"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| {
                step.set(AddStep::Choose);
                open.set(true);
            }
        >
            {move || tr!("finance-add")}
        </button>
        <Show when=move || open.get()>
            <button
                class="finance-dialog-backdrop"
                type="button"
                aria-label=move || tr!("finance-close-dialog")
                on:click=move |_| close.run(())
            ></button>
            <PopupModal data_testid="finance-add-dialog">
                <section
                    class=move || {
                        if step.get() == AddStep::Choose {
                            "finance-dialog popup-modal-panel"
                        } else {
                            "finance-dialog finance-dialog-form popup-modal-panel"
                        }
                    }
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || dialog_title(step.get())
                >
                    <header class="finance-dialog-header">
                        <h2>{move || dialog_title(step.get())}</h2>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-label=move || tr!("finance-close-dialog")
                            data-testid="finance-dialog-close"
                            on:click=move |_| close.run(())
                        >
                            "×"
                        </button>
                    </header>
                    {move || match step.get() {
                        AddStep::Choose => view! {
                            <div class="finance-add-choice">
                                <button
                                    class="btn btn-ghost"
                                    type="button"
                                    data-testid="finance-add-gig"
                                    on:click=move |_| step.set(AddStep::Gig)
                                >
                                    {move || tr!("finance-add-gig")}
                                </button>
                                <button
                                    class="btn btn-ghost"
                                    type="button"
                                    data-testid="finance-add-expense"
                                    on:click=move |_| step.set(AddStep::Expense)
                                >
                                    {move || tr!("finance-add-expense")}
                                </button>
                            </div>
                        }.into_any(),
                        AddStep::Gig => view! { <GigFormLoader gig_id=None/> }.into_any(),
                        AddStep::Expense => view! {
                            <ExpenseFormLoader expense_id=None current_member=current_member.get_value()/>
                        }.into_any(),
                    }}
                </section>
            </PopupModal>
        </Show>
    }
}

fn dialog_title(step: AddStep) -> String {
    match step {
        AddStep::Choose => tr!("finance-add"),
        AddStep::Gig => tr!("finance-add-gig"),
        AddStep::Expense => tr!("finance-add-expense"),
    }
}
