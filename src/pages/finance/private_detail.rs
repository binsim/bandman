use super::api::finance_private_expense;
use super::detail::PRIVATE_HOME;
use super::expense_detail::FinanceExpenseDetailLayout;
use super::form::{FinanceDetailLoad, FinanceIdPage};
use super::money::money;
use crate::models::PrivateExpenseDetail;
use leptos::prelude::*;
use leptos_fluent::tr;
use uuid::Uuid;

#[component]
pub fn FinancePrivateDetailPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! { <PrivateDetailLoader expense_id=id/> }.into_any())/>
    }
}

#[component]
fn PrivateDetailLoader(expense_id: Uuid) -> impl IntoView {
    let expense = Resource::new(
        move || expense_id,
        |id| async move { finance_private_expense(id).await },
    );
    view! {
        <FinanceDetailLoad
            data=expense
            view=Callback::new(|detail| view! { <PrivateDetailView detail/> }.into_any())
        />
    }
}

#[component]
fn PrivateDetailView(detail: PrivateExpenseDetail) -> impl IntoView {
    let expense_id = detail.id;
    view! {
        <FinanceExpenseDetailLayout
            test_id="finance-private-detail"
            title=detail.description.clone()
            date=detail.spent_on
            edit_href=format!("/finance/private/{expense_id}/edit")
            edit_test_id="finance-edit-private"
            delete_test_id="finance-delete-private"
            expense_id
            receipt_name=detail.receipt_name.clone()
            private=true
            back_href=PRIVATE_HOME.to_string()
        >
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
        </FinanceExpenseDetailLayout>
    }
}
