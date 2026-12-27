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
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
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
                    <p class="muted">{move || tr!("finance-expenses")}</p>
                    <p class="finance-result" data-testid="finance-private-total">
                        {move || money(data.total_cents)}
                    </p>
                </div>
            </div>
        </section>
        <section class="card finance-list" data-testid="finance-private-list">
            <header>
                <h2>{move || tr!("finance-expenses")}</h2>
                <a
                    class="btn btn-primary btn-sm finance-list-add"
                    href="/finance/private/new"
                    data-testid="finance-add-private"
                    aria-label=move || tr!("finance-add-expense")
                >
                    "+"
                </a>
            </header>
            {if expenses.is_empty() {
                view! { <p class="muted">{move || tr!("finance-empty-expenses")}</p> }.into_any()
            } else {
                expenses.into_iter().map(|expense| view! { <PrivateRow expense/> }).collect_view().into_any()
            }}
        </section>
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
