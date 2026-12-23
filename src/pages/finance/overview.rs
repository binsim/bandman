use super::api::finance_overview;
use super::dialog::{FinanceAddDialog, FinanceAddKind};
use super::money::{format_date, money, signed_money};
use crate::models::{FinanceEntry, FinanceOpenPayout, FinanceOverview, Member};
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

#[component]
pub fn FinanceOverviewPanel(
    year: RwSignal<i32>,
    years: RwSignal<Vec<i32>>,
    current_member: Member,
) -> impl IntoView {
    let overview = Resource::new(
        move || year.get(),
        |year| async move { finance_overview(year).await },
    );
    Effect::new(move |_| {
        if let Some(Ok(data)) = overview.get() {
            years.set(data.years);
        }
    });

    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match overview.get() {
                Some(Ok(data)) => view! { <OverviewLoaded data current_member=current_member.clone()/> }.into_any(),
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn OverviewLoaded(
    data: FinanceOverview,
    current_member: Member,
) -> impl IntoView {
    let open_payouts = data.open_payouts.clone();
    let mut gigs = Vec::new();
    let mut expenses = Vec::new();
    for entry in data.entries {
        match entry {
            FinanceEntry::Gig { .. } => gigs.push(entry),
            FinanceEntry::Expense { .. } => expenses.push(entry),
        }
    }
    view! {
        <section class="card finance-summary" data-testid="finance-summary">
            <div>
                <p class="muted">{move || tr!("finance-result")}</p>
                <p class="finance-result" data-testid="finance-result">{money(data.result_cents)}</p>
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
        </section>
        {(!open_payouts.is_empty()).then(|| view! { <OpenPayouts payouts=open_payouts/> })}
        <div class="finance-lists" data-testid="finance-list">
            <section class="card finance-list" data-testid="finance-gig-list">
                <header>
                    <h2>{move || tr!("finance-gigs")}</h2>
                    <FinanceAddDialog kind=FinanceAddKind::Gig current_member=current_member.clone()/>
                </header>
                {if gigs.is_empty() {
                    view! { <p class="muted">{move || tr!("finance-empty-gigs")}</p> }.into_any()
                } else {
                    gigs.into_iter().map(|entry| view! { <FinanceRow entry/> }).collect_view().into_any()
                }}
            </section>
            <section class="card finance-list" data-testid="finance-expense-list">
                <header>
                    <h2>{move || tr!("finance-expenses")}</h2>
                    <FinanceAddDialog kind=FinanceAddKind::Expense current_member=current_member/>
                </header>
                {if expenses.is_empty() {
                    view! { <p class="muted">{move || tr!("finance-empty-expenses")}</p> }.into_any()
                } else {
                    expenses.into_iter().map(|entry| view! { <FinanceRow entry/> }).collect_view().into_any()
                }}
            </section>
        </div>
    }
}

#[component]
fn OpenPayouts(payouts: Vec<FinanceOpenPayout>) -> impl IntoView {
    view! {
        <section class="card finance-list" data-testid="finance-open-payouts">
            <header>
                <h2>
                    {move || tr!("finance-open-payouts")}
                    <span>{move || tr!("finance-open-payouts-hint")}</span>
                </h2>
            </header>
            {payouts.into_iter().map(|item| view! {
                <div class="finance-row" data-testid="finance-open-payout-row">
                    <strong>{item.name}</strong>
                    <span class="finance-amounts">{signed_money(item.open_cents)}</span>
                </div>
            }).collect_view()}
        </section>
    }
}

#[component]
fn FinanceRow(entry: FinanceEntry) -> impl IntoView {
    match entry {
        FinanceEntry::Gig {
            id,
            name,
            date,
            fee_cents,
            deduction_cents,
            unpaid,
        } => {
            let href = format!("/finance/gig/{id}");
            view! {
                <A href=href attr:class="finance-row" attr:data-testid="finance-gig-row">
                    <span>
                        <strong>{name}</strong>
                        <span class="muted">{format_date(date)}</span>
                        {fee_cents.is_none().then(|| view! {
                            <span class="finance-hint" data-testid="finance-fee-missing">
                                {tr!("finance-fee-missing")}
                            </span>
                        })}
                        {unpaid.then(|| view! {
                            <span class="finance-hint" data-testid="finance-unpaid-hint">
                                {tr!("finance-unpaid")}
                            </span>
                        })}
                    </span>
                    <span class="finance-amounts">
                        {fee_cents.map(|fee_cents| view! {
                            <span class="finance-income">{signed_money(fee_cents)}</span>
                        })}
                        {(deduction_cents > 0).then(|| view! {
                            <span class="muted">{signed_money(-deduction_cents)}</span>
                        })}
                    </span>
                </A>
            }
            .into_any()
        }
        FinanceEntry::Expense {
            id,
            description,
            date,
            amount_cents,
            open_cents,
        } => {
            let href = format!("/finance/expense/{id}");
            view! {
                <A href=href attr:class="finance-row" attr:data-testid="finance-expense-row">
                    <span>
                        <strong>{description}</strong>
                        <span class="muted">{format_date(date)}</span>
                        {(open_cents > 0).then(|| view! {
                            <span class="finance-hint" data-testid="finance-open-hint">
                                {tr!("finance-open-amount", {"amount" => money(open_cents)})}
                            </span>
                        })}
                    </span>
                    <span class="finance-amounts">{signed_money(-amount_cents)}</span>
                </A>
            }
            .into_any()
        }
    }
}
