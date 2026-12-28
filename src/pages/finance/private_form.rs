use super::detail::PRIVATE_HOME;
use super::expense_form::PrivateExpenseForm;
use leptos::prelude::*;

#[component]
pub fn FinancePrivateNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <PrivateExpenseForm
                expense_id=None
                test_id="finance-private-new"
                title_key="finance-add-private"
                back_href=PRIVATE_HOME.to_string()
                back_label_key="finance-back-to-private"
            />
        </super::FinanceGate>
    }
}

#[component]
pub fn FinancePrivateEditPage() -> impl IntoView {
    let expense_id = super::detail::finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match expense_id.get() {
                Some(id) => view! {
                    <PrivateExpenseForm
                        expense_id=Some(id)
                        test_id="finance-private-edit"
                        title_key="finance-edit-private"
                        back_href=format!("/finance/private/{id}")
                        back_label_key="finance-back"
                    />
                }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}
