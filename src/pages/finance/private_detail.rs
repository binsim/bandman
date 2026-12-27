use super::api::{finance_delete_private_expense, finance_private_expense};
use super::detail::{FinanceDetailHeader, finance_route_id, spawn_finance_delete_to};
use super::money::money;
use crate::components::confirm_dialog::ConfirmDeleteDialog;
use crate::models::PrivateExpenseDetail;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

const PRIVATE_HOME: &str = "/finance?tab=private";

#[component]
pub fn FinancePrivateDetailPage() -> impl IntoView {
    let expense_id = finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match expense_id.get() {
                Some(id) => view! { <PrivateDetailLoader expense_id=id/> }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
fn PrivateDetailLoader(expense_id: Uuid) -> impl IntoView {
    let expense = Resource::new(
        move || expense_id,
        |id| async move { finance_private_expense(id).await },
    );
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match expense.get() {
                Some(Ok(detail)) => view! { <PrivateDetailView detail/> }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn PrivateDetailView(detail: PrivateExpenseDetail) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let expense_id = detail.id;
    let navigate = use_navigate();
    let delete = Callback::new({
        let navigate = navigate.clone();
        move |_| {
            spawn_finance_delete_to(pending, error, navigate.clone(), PRIVATE_HOME, move || {
                finance_delete_private_expense(expense_id)
            });
        }
    });

    view! {
        <section class="finance-detail finance-expense-detail" data-testid="finance-private-detail">
            <div class="finance-expense-main">
                <FinanceDetailHeader
                    title=detail.description.clone()
                    date=detail.spent_on
                    edit_href=format!("/finance/private/{expense_id}/edit")
                    edit_test_id="finance-edit-private"
                    delete_test_id="finance-delete-private"
                    hide_delete=true
                    back_href=PRIVATE_HOME.to_string()
                    on_delete=Callback::new(move |_| {
                        error.set(None);
                        confirming.set(true);
                    })
                />
            </div>
            <div class="finance-expense-layout">
                <div class="finance-expense-main">
                    <section class="card finance-statement" data-testid="finance-private-summary-detail">
                        <table class="finance-statement-table">
                            <tbody>
                                <tr>
                                    <td>{move || tr!("finance-amount")}</td>
                                    <td class="finance-amount">{move || money(detail.amount_cents)}</td>
                                </tr>
                            </tbody>
                        </table>
                    </section>
                </div>
                <aside class="finance-expense-sidebar">
                    <super::receipt::ExpenseReceiptPanel
                        expense_id
                        initial_name=detail.receipt_name.clone()
                        private=true
                    />
                    <button class="btn btn-ghost btn-danger btn-sm finance-expense-delete-button"
                        type="button" data-testid="finance-delete-private"
                        on:click=move |_| {
                            error.set(None);
                            confirming.set(true);
                        }>
                        {move || tr!("finance-delete")}
                    </button>
                </aside>
            </div>
            <ConfirmDeleteDialog
                open=confirming
                pending
                title=Signal::derive(move || tr!("finance-delete-expense-title"))
                message=Signal::derive({
                    let name = detail.description.clone();
                    move || tr!("finance-delete-confirm", {"name" => name.clone()})
                })
                confirm_label=Signal::derive(move || tr!("finance-delete"))
                error=Signal::derive(move || error.get())
                on_confirm=delete
                dialog_test_id="finance-delete-dialog"
                confirm_test_id="finance-confirm-delete"
                cancel_test_id="finance-cancel-delete"
            />
        </section>
    }
}
