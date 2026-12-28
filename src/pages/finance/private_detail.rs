use super::api::{finance_delete_private_expense, finance_private_expense};
use super::detail::{PRIVATE_HOME, finance_route_id, spawn_finance_delete_to};
use super::expense_detail::FinanceExpenseDetailLayout;
use super::money::money;
use crate::models::PrivateExpenseDetail;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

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
        <Suspense fallback=|| view! { <super::detail::FinanceDetailLoading/> }>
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
            confirming
            pending
            error
            delete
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
