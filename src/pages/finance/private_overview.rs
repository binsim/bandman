use super::api::finance_private_overview;
use super::money::{format_date, money, signed_money};
use crate::models::{PrivateExpenseRow, PrivateOverview};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;

pub fn finance_private_overview_resource(
    year: RwSignal<i32>,
) -> Resource<Result<PrivateOverview, ServerFnError>> {
    Resource::new(
        move || year.get(),
        |year| async move { finance_private_overview(year).await },
    )
}

#[component]
pub fn FinancePrivatePanel(
    overview: Resource<Result<PrivateOverview, ServerFnError>>,
) -> impl IntoView {
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match overview.get() {
                Some(Ok(data)) => view! { <PrivateLoaded data/> }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn PrivateLoaded(data: PrivateOverview) -> impl IntoView {
    let expenses = data.expenses;
    view! {
        <section class="card finance-summary" data-testid="finance-private-summary">
            <div class="finance-summary-main">
                <div>
                    <p class="muted">{move || tr!("finance-tab-private")}</p>
                    <p class="finance-result" data-testid="finance-private-total">
                        {move || money(data.total_cents)}
                    </p>
                </div>
            </div>
        </section>
        <super::overview::FinanceListCard
            title_key="finance-expenses"
            add_href="/finance/private/new"
            add_test_id="finance-add-private"
            add_label_key="finance-add-private"
            empty_key="finance-empty-expenses"
            list_test_id="finance-private-list"
            empty=expenses.is_empty()
        >
            {expenses.into_iter().map(|expense| view! { <PrivateRow expense/> }).collect_view()}
        </super::overview::FinanceListCard>
    }
}

#[component]
fn PrivateRow(expense: PrivateExpenseRow) -> impl IntoView {
    let href = format!("/finance/private/{}", expense.id);
    view! {
        <A href=href attr:class="finance-row" attr:data-testid="finance-private-row">
            <span>
                <strong>{expense.description}</strong>
                <span class="muted">{move || format_date(expense.date)}</span>
            </span>
            <span class="finance-amounts">
                <span>{move || signed_money(-expense.amount_cents)}</span>
            </span>
        </A>
    }
}
