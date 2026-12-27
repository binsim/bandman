use super::api::finance_overview;
use super::money::{format_date, money, signed_money};
use crate::models::{FinanceExpenseRow, FinanceGigRow, FinanceOverview};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;

#[component]
pub fn FinanceYearSelect(year: RwSignal<i32>, years: RwSignal<Vec<i32>>) -> impl IntoView {
    view! {
        <label class="finance-year">
            <span class="sr-only">{move || tr!("finance-year")}</span>
            <select
                class="select"
                data-testid="finance-year"
                prop:value=move || year.get().to_string()
                on:change=move |event| {
                    if let Ok(value) = event_target_value(&event).parse::<i32>() {
                        year.set(value);
                    }
                }
            >
                {move || years.get().into_iter().map(|item| view! { <option value=item.to_string()>{item}</option> }).collect_view()}
            </select>
        </label>
    }
}

pub fn finance_overview_resource(
    year: RwSignal<i32>,
) -> Resource<Result<FinanceOverview, ServerFnError>> {
    Resource::new(
        move || year.get(),
        |year| async move { finance_overview(year).await },
    )
}

#[component]
pub fn FinanceOverviewPanel(
    overview: Resource<Result<FinanceOverview, ServerFnError>>,
    years: RwSignal<Vec<i32>>,
) -> impl IntoView {
    Effect::new(move |_| {
        if let Some(Ok(data)) = overview.get() {
            years.set(data.years);
        }
    });

    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match overview.get() {
                Some(Ok(data)) => view! { <OverviewLoaded data/> }.into_any(),
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn OverviewLoaded(data: FinanceOverview) -> impl IntoView {
    let summary = data.clone();
    let gigs = data.gigs;
    let expenses = data.expenses;
    view! {
        <YearSummary data=summary/>
        <div class="finance-lists" data-testid="finance-list">
            <section class="card finance-list" data-testid="finance-gig-list">
                <header>
                    <h2>{move || tr!("finance-gigs")}</h2>
                    <a
                        class="btn btn-primary btn-sm finance-list-add"
                        href="/finance/gig/new"
                        data-testid="finance-add-gig"
                        aria-label=move || tr!("finance-add-gig")
                    >
                        "+"
                    </a>
                </header>
                {if gigs.is_empty() {
                    view! { <p class="muted">{move || tr!("finance-empty-gigs")}</p> }.into_any()
                } else {
                    gigs.into_iter().map(|gig| view! { <GigRow gig/> }).collect_view().into_any()
                }}
            </section>
            <section class="card finance-list" data-testid="finance-expense-list">
                <header>
                    <h2>{move || tr!("finance-expenses")}</h2>
                    <a
                        class="btn btn-primary btn-sm finance-list-add"
                        href="/finance/expense/new"
                        data-testid="finance-add-expense"
                        aria-label=move || tr!("finance-add-expense")
                    >
                        "+"
                    </a>
                </header>
                {if expenses.is_empty() {
                    view! { <p class="muted">{move || tr!("finance-empty-expenses")}</p> }.into_any()
                } else {
                    expenses.into_iter().map(|expense| view! { <ExpenseRow expense/> }).collect_view().into_any()
                }}
            </section>
        </div>
    }
}

#[component]
fn YearSummary(data: FinanceOverview) -> impl IntoView {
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
                    <p class=result_class data-testid="finance-result">{move || money(data.result_cents)}</p>
                </div>
                <div class="finance-summary-breakdown">
                    <p>
                        <span>{move || tr!("finance-income")}</span>
                        <strong class="finance-income">{move || signed_money(data.income_cents)}</strong>
                    </p>
                    <p>
                        <span>{move || tr!("finance-expenses")}</span>
                        <strong>{move || signed_money(-data.expense_cents)}</strong>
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

#[component]
fn GigRow(gig: FinanceGigRow) -> impl IntoView {
    let href = format!("/finance/gig/{}", gig.id);
    view! {
        <A href=href attr:class="finance-row" attr:data-testid="finance-gig-row">
            <span>
                <strong>{gig.name}</strong>
                <span class="muted">{move || format_date(gig.date)}</span>
                {gig.fee_cents.is_none().then(|| view! {
                    <span class="finance-hint" data-testid="finance-fee-missing">
                        {move || tr!("finance-fee-missing")}
                    </span>
                })}
                {gig.unpaid.then(|| view! {
                    <span class="finance-hint" data-testid="finance-unpaid-hint">
                        {move || tr!("finance-unpaid")}
                    </span>
                })}
            </span>
            <span class="finance-amounts">
                {gig.fee_cents.map(|fee_cents| view! {
                    <span class="finance-income">{move || signed_money(fee_cents)}</span>
                })}
                {(gig.deduction_cents > 0).then(|| view! {
                    <span class="muted finance-row-note">
                        <span>{move || tr!("finance-gig-deductions")}</span>
                        {move || signed_money(-gig.deduction_cents)}
                    </span>
                })}
            </span>
        </A>
    }
}

#[component]
fn ExpenseRow(expense: FinanceExpenseRow) -> impl IntoView {
    let href = format!("/finance/expense/{}", expense.id);
    view! {
        <A href=href attr:class="finance-row" attr:data-testid="finance-expense-row">
            <span>
                <strong>{expense.description}</strong>
                <span class="muted">{move || format_date(expense.date)}</span>
            </span>
            <span class="finance-amounts">
                <span>{move || signed_money(-expense.amount_cents)}</span>
                {if expense.open_cents > 0 {
                    view! {
                        <span class="finance-hint finance-row-note" data-testid="finance-open-hint">
                            <span>{move || tr!("finance-open")}</span>
                            {move || money(expense.open_cents)}
                        </span>
                    }.into_any()
                } else {
                    view! {
                        <span class="finance-settled" data-testid="finance-repaid-hint">
                            {move || tr!("finance-repaid")}
                        </span>
                    }.into_any()
                }}
            </span>
        </A>
    }
}
