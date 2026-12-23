use super::money::{money, signed_money};
use crate::models::FinanceOverview;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn YearSummary(data: FinanceOverview) -> impl IntoView {
    let band_expense_cents =
        (data.expense_cents - data.gig_cost_cents - data.member_share_cents).max(0);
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
            <ShareBar
                income_cents=data.income_cents
                gig_cost_cents=data.gig_cost_cents
                member_share_cents=data.member_share_cents
                band_expense_cents
                result_cents=data.result_cents
            />
            {(data.missing_fee_count > 0).then(|| view! {
                <p class="finance-hint" data-testid="finance-missing-fees">
                    {move || tr!("finance-missing-fees", {"count" => data.missing_fee_count})}
                </p>
            })}
        </section>
    }
}

#[component]
fn ShareBar(
    income_cents: i64,
    gig_cost_cents: i64,
    member_share_cents: i64,
    band_expense_cents: i64,
    result_cents: i64,
) -> impl IntoView {
    let rest_cents = result_cents.max(0);
    let total = if result_cents >= 0 && income_cents > 0 {
        income_cents
    } else {
        gig_cost_cents + member_share_cents + band_expense_cents
    };
    let show = total > 0;
    view! {
        {show.then(|| view! {
            <div class="finance-share" data-testid="finance-share">
                <p class="muted">{move || tr!("finance-share-title")}</p>
                <div class="finance-share-bar" aria-hidden="true">
                    <span class="is-costs" style=width_style(gig_cost_cents, total)></span>
                    <span class="is-members" style=width_style(member_share_cents, total)></span>
                    <span class="is-expenses" style=width_style(band_expense_cents, total)></span>
                    <span class="is-rest" style=width_style(rest_cents, total)></span>
                </div>
                <ul class="finance-share-legend">
                    {(gig_cost_cents > 0).then(|| view! {
                        <li>
                            <span class="finance-share-swatch is-costs"></span>
                            <span>{move || tr!("finance-share-costs")}</span>
                            <strong>{money(gig_cost_cents)}</strong>
                        </li>
                    })}
                    {(member_share_cents > 0).then(|| view! {
                        <li>
                            <span class="finance-share-swatch is-members"></span>
                            <span>{move || tr!("finance-share-members")}</span>
                            <strong>{money(member_share_cents)}</strong>
                        </li>
                    })}
                    {(band_expense_cents > 0).then(|| view! {
                        <li>
                            <span class="finance-share-swatch is-expenses"></span>
                            <span>{move || tr!("finance-share-expenses")}</span>
                            <strong>{money(band_expense_cents)}</strong>
                        </li>
                    })}
                    <li>
                        <span class="finance-share-swatch is-rest"></span>
                        <span>{move || tr!("finance-share-rest")}</span>
                        <strong>{money(result_cents)}</strong>
                    </li>
                </ul>
            </div>
        })}
    }
}

fn width_style(part: i64, total: i64) -> String {
    let width = if total <= 0 || part <= 0 {
        0
    } else {
        part.saturating_mul(100) / total
    };
    format!("width: {width}%")
}
