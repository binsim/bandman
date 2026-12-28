use super::api::{finance_delete_expense, finance_delete_private_expense, finance_expense};
use super::detail::{
    FinanceDeleteDialog, FinanceDetailHeader, PRIVATE_HOME, spawn_finance_delete_to,
};
use super::form::{FinanceDetailLoad, FinanceIdPage};
use super::money::{format_date, money, signed_money};
use crate::models::ExpenseDetail;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseDetailPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! { <ExpenseDetailLoader expense_id=id/> }.into_any())/>
    }
}

#[component]
fn ExpenseDetailLoader(expense_id: Uuid) -> impl IntoView {
    let expense = Resource::new(
        move || expense_id,
        |id| async move { finance_expense(id).await },
    );
    view! {
        <FinanceDetailLoad
            data=expense
            view=Callback::new(|detail| view! { <ExpenseDetailView detail/> }.into_any())
        />
    }
}

#[component]
fn ExpenseDetailView(detail: ExpenseDetail) -> impl IntoView {
    let expense_id = detail.id;
    let open = detail.amount_cents - detail.repaid_cents;
    let payer_name = detail.paid_by_name.clone();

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
    #[prop(optional)] payer_name: Option<String>,
    #[prop(optional)] back_href: Option<String>,
    children: Children,
) -> impl IntoView {
    let name = title.clone();
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let navigate = use_navigate();
    let delete = Callback::new({
        let navigate = navigate.clone();
        move |_| {
            if private {
                spawn_finance_delete_to(
                    pending,
                    error,
                    navigate.clone(),
                    PRIVATE_HOME,
                    move || finance_delete_private_expense(expense_id),
                );
            } else {
                spawn_finance_delete_to(pending, error, navigate.clone(), "/finance", move || {
                    finance_delete_expense(expense_id)
                });
            }
        }
    });
    let back_label_key = if private {
        "finance-back-to-private"
    } else {
        "finance-back-to-overview"
    };
    view! {
        <section class="finance-detail finance-expense-detail" data-testid=test_id>
            <FinanceDetailHeader
                title
                date
                edit_href
                edit_test_id
                payer_name=payer_name.unwrap_or_default()
                back_href=back_href.unwrap_or_else(|| "/finance".to_string())
                back_label_key
            />
            <div class="wishlist-issue-layout finance-expense-layout">
                <div class="wishlist-issue-main finance-expense-main">
                    {children()}
                </div>
                <aside class="wishlist-issue-sidebar finance-expense-sidebar">
                    <super::receipt::ExpenseReceiptPanel
                        expense_id
                        initial_name=receipt_name
                        private
                    />
                    <section class="wishlist-issue-sidebar-section wishlist-delete-panel">
                        <button class="btn btn-ghost btn-danger btn-sm wishlist-delete-button"
                            type="button" data-testid=delete_test_id
                            on:click=move |_| {
                                error.set(None);
                                confirming.set(true);
                            }>
                            {move || tr!("finance-delete")}
                        </button>
                    </section>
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
