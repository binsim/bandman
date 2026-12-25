use super::money::{money, signed_money};
use crate::models::FinanceOverview;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn YearSummary(data: FinanceOverview) -> impl IntoView {
    let result_class = if data.result_cents > 0 {
        "finance-result is-positive"
    } else if data.result_cents < 0 {
        "finance-result is-negative"
    } else {
        "finance-result"
    };
    view! {
        <section class="card finance-summary" data-testid="finance-summary">
            <div class="finance-summary-main">
                <div>
                    <p class="muted">{move || tr!("finance-result")}</p>
                    <p class=result_class data-testid="finance-result">{money(data.result_cents)}</p>
                </div>
                <div class="finance-summary-breakdown">
                    <p>
                        <span>{move || tr!("finance-income")}</span>
                        <strong class="finance-income">{signed_money(data.income_cents)}</strong>
                    </p>
                    <p>
                        <span>{move || tr!("finance-expenses")}</span>
                        <strong>{signed_money(-data.expense_cents)}</strong>
                    </p>
                </div>
            </div>
            {(data.missing_fee_count > 0).then(|| view! {
                <p class="finance-hint" data-testid="finance-missing-fees">
                    {move || tr!("finance-missing-fees", {"count" => data.missing_fee_count})}
                </p>
            })}
        </section>
    }
}
