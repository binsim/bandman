use super::api::{finance_delete_expense, finance_expense};
use super::detail::{FinanceDetailHeader, finance_route_id, spawn_finance_delete};
use super::money::{format_date, money, signed_money};
use crate::components::confirm_dialog::ConfirmDeleteDialog;
use crate::models::ExpenseDetail;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseDetailPage() -> impl IntoView {
    let expense_id = finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match expense_id.get() {
                Some(id) => view! { <ExpenseDetailLoader expense_id=id/> }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
fn ExpenseDetailLoader(expense_id: Uuid) -> impl IntoView {
    let expense = Resource::new(
        move || expense_id,
        |id| async move { finance_expense(id).await },
    );
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match expense.get() {
                Some(Ok(detail)) => view! { <ExpenseDetailView detail/> }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn ExpenseDetailView(detail: ExpenseDetail) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let expense_id = detail.id;
    let open = detail.amount_cents - detail.repaid_cents;
    let payer_name = detail.paid_by_name.clone();
    let navigate = use_navigate();
    let delete = Callback::new({
        let navigate = navigate.clone();
        move |_| {
            spawn_finance_delete(pending, error, navigate.clone(), move || {
                finance_delete_expense(expense_id)
            });
        }
    });

    view! {
        <section class="finance-detail finance-expense-detail" data-testid="finance-expense-detail">
            <div class="finance-expense-main">
                <FinanceDetailHeader
                    title=detail.description.clone()
                    date=detail.spent_on
                    edit_href=format!("/finance/expense/{expense_id}/edit")
                    edit_test_id="finance-edit-expense"
                    delete_test_id="finance-delete-expense"
                    hide_delete=true
                    payer_name=payer_name
                    on_delete=Callback::new(move |_| {
                        error.set(None);
                        confirming.set(true);
                    })
                />
            </div>
            <div class="finance-expense-layout">
                <div class="finance-expense-main">
                    <section class="card finance-statement" data-testid="finance-expense-summary">
                        <table class="finance-statement-table">
                            <tbody>
                                <tr>
                                    <td>{move || tr!("finance-amount")}</td>
                                    <td class="finance-amount">{move || money(detail.amount_cents)}</td>
                                </tr>
                                {detail.repayments.into_iter().map(|item| {
                                    let href = format!("/finance/gig/{}", item.gig_id);
                                    view! {
                                        <tr data-testid="finance-repayment-row">
                                            <td>
                                                <A href=href attr:class="finance-statement-link finance-statement-party">
                                                    <strong>{item.gig_name}</strong>
                                                    {" "}
                                                    <span class="muted">{move || format_date(item.played_on)}</span>
                                                </A>
                                            </td>
                                            <td class="finance-amount">{move || signed_money(-item.amount_cents)}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                            <tfoot>
                                <tr class="finance-statement-total">
                                    <td>{move || tr!("finance-open")}</td>
                                    <td class="finance-amount" data-testid="finance-open-hint">{move || money(open)}</td>
                                </tr>
                            </tfoot>
                        </table>
                    </section>
                </div>
                <aside class="finance-expense-sidebar">
                    <super::receipt::ExpenseReceiptPanel
                        expense_id
                        initial_name=detail.receipt_name.clone()
                    />
                    <button class="btn btn-ghost btn-danger btn-sm finance-expense-delete-button"
                        type="button" data-testid="finance-delete-expense"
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
