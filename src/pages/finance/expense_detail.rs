use super::api::{finance_delete_expense, finance_expense};
use super::detail::{
    FinanceDeleteDialog, FinanceDetailHeader, finance_route_id, spawn_finance_delete,
};
use super::money::{format_date, money, signed_money};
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
        <Suspense fallback=|| view! { <super::detail::FinanceDetailLoading/> }>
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
        <FinanceExpenseDetailLayout
            test_id="finance-expense-detail"
            title=detail.description.clone()
            date=detail.spent_on
            edit_href=format!("/finance/expense/{expense_id}/edit")
            edit_test_id="finance-edit-expense"
            delete_test_id="finance-delete-expense"
            expense_id
            receipt_name=detail.receipt_name.clone()
            private=false
            confirming
            pending
            error
            delete
            payer_name
        >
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
        </FinanceExpenseDetailLayout>
    }
}

#[component]
pub(super) fn FinanceExpenseDetailLayout(
    test_id: &'static str,
    title: String,
    date: chrono::NaiveDate,
    edit_href: String,
    edit_test_id: &'static str,
    delete_test_id: &'static str,
    expense_id: Uuid,
    receipt_name: Option<String>,
    private: bool,
    confirming: RwSignal<bool>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    delete: Callback<()>,
    #[prop(optional)] payer_name: Option<String>,
    #[prop(optional)] back_href: Option<String>,
    children: Children,
) -> impl IntoView {
    let name = title.clone();
    let back_label_key = if private {
        "finance-back-to-private"
    } else {
        "finance-back-to-overview"
    };
    view! {
        <section class="finance-detail finance-expense-detail" data-testid=test_id>
            <div class="finance-expense-main">
                <FinanceDetailHeader
                    title
                    date
                    edit_href
                    edit_test_id
                    delete_test_id
                    hide_delete=true
                    payer_name=payer_name.unwrap_or_default()
                    back_href=back_href.unwrap_or_else(|| "/finance".to_string())
                    back_label_key

                    on_delete=Callback::new(move |_| {
                        error.set(None);
                        confirming.set(true);
                    })
                />
            </div>
            <div class="finance-expense-layout">
                <div class="finance-expense-main">
                    {children()}
                </div>
                <aside class="finance-expense-sidebar">
                    <super::receipt::ExpenseReceiptPanel
                        expense_id
                        initial_name=receipt_name
                        private
                    />
                    <button class="btn btn-ghost btn-danger btn-sm finance-expense-delete-button"
                        type="button" data-testid=delete_test_id
                        on:click=move |_| {
                            error.set(None);
                            confirming.set(true);
                        }>
                        {move || tr!("finance-delete")}
                    </button>
                </aside>
            </div>
            <FinanceDeleteDialog
                open=confirming
                pending
                error
                name
                title_key="finance-delete-expense-title"
                on_confirm=delete
            />
        </section>
    }
}
