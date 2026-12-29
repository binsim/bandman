use super::api::{
    finance_delete_expense, finance_delete_private_expense, finance_expense,
    finance_private_expense,
};
use super::detail::{
    EXPENSE_SHELL, FinanceDeleteDialog, FinanceDetailHeader, PRIVATE_HOME, spawn_finance_delete_to,
};
use super::form::{FinanceDetailLoad, FinanceIdPage};
use super::money::{format_date, money, signed_money};
use crate::models::ExpenseRepayment;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseDetailPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! {
            <ExpenseDetailLoader expense_id=id private=false/>
        }.into_any())/>
    }
}

#[component]
pub fn FinancePrivateDetailPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! {
            <ExpenseDetailLoader expense_id=id private=true/>
        }.into_any())/>
    }
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
struct ExpenseDetailSeed {
    id: Uuid,
    description: String,
    spent_on: chrono::NaiveDate,
    amount_cents: i64,
    receipt_name: Option<String>,
    paid_by_name: Option<String>,
    repaid_cents: i64,
    repayments: Vec<ExpenseRepayment>,
}

#[component]
fn ExpenseDetailLoader(expense_id: Uuid, private: bool) -> impl IntoView {
    let expense = Resource::new(
        move || (expense_id, private),
        |(id, private)| async move { load_expense_detail(id, private).await },
    );
    view! {
        <FinanceDetailLoad
            data=expense
            view=Callback::new(move |detail| view! {
                <ExpenseDetailView detail private/>
            }.into_any())
        />
    }
}

async fn load_expense_detail(
    expense_id: Uuid,
    private: bool,
) -> Result<ExpenseDetailSeed, ServerFnError> {
    if private {
        let detail = finance_private_expense(expense_id).await?;
        Ok(ExpenseDetailSeed {
            id: detail.id,
            description: detail.description,
            spent_on: detail.spent_on,
            amount_cents: detail.amount_cents,
            receipt_name: detail.receipt_name,
            paid_by_name: None,
            repaid_cents: 0,
            repayments: Vec::new(),
        })
    } else {
        let detail = finance_expense(expense_id).await?;
        Ok(ExpenseDetailSeed {
            id: detail.id,
            description: detail.description,
            spent_on: detail.spent_on,
            amount_cents: detail.amount_cents,
            receipt_name: detail.receipt_name,
            paid_by_name: Some(detail.paid_by_name),
            repaid_cents: detail.repaid_cents,
            repayments: detail.repayments,
        })
    }
}

#[component]
fn ExpenseDetailView(detail: ExpenseDetailSeed, private: bool) -> impl IntoView {
    let expense_id = detail.id;
    let open = detail.amount_cents - detail.repaid_cents;
    let name = detail.description.clone();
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
    let (
        test_id,
        edit_href,
        edit_test_id,
        delete_test_id,
        back_href,
        back_label_key,
        summary_test_id,
    ) = if private {
        (
            "finance-private-detail",
            format!("/finance/private/{expense_id}/edit"),
            "finance-edit-private",
            "finance-delete-private",
            PRIVATE_HOME.to_string(),
            "finance-back-to-private",
            "finance-private-summary-detail",
        )
    } else {
        (
            "finance-expense-detail",
            format!("/finance/expense/{expense_id}/edit"),
            "finance-edit-expense",
            "finance-delete-expense",
            "/finance".to_string(),
            "finance-back-to-overview",
            "finance-expense-summary",
        )
    };
    view! {
        <section class=EXPENSE_SHELL data-testid=test_id>
            <FinanceDetailHeader
                title=detail.description.clone()
                date=detail.spent_on
                edit_href
                edit_test_id
                delete_test_id
                payer_name=detail.paid_by_name.clone()
                back_href
                back_label_key
                on_delete=Callback::new(move |_| {
                    error.set(None);
                    confirming.set(true);
                })
            />
            <div class="wishlist-issue-layout finance-expense-layout">
                <div class="wishlist-issue-main finance-expense-main">
                    <section class="card finance-statement" data-testid=summary_test_id>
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
                            {(!private).then(|| view! {
                                <tfoot>
                                    <tr class="finance-statement-total">
                                        <td>{move || tr!("finance-open")}</td>
                                        <td class="finance-amount" data-testid="finance-open-hint">{move || money(open)}</td>
                                    </tr>
                                </tfoot>
                            })}
                        </table>
                    </section>
                </div>
                <aside class="wishlist-issue-sidebar finance-expense-sidebar">
                    <super::receipt::ExpenseReceiptPanel
                        expense_id=Some(expense_id)
                        initial_name=detail.receipt_name.clone()
                        private
                    />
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
