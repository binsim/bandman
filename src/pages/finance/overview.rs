use super::api::finance_overview;
use super::dialog::{FinanceAddDialog, FinanceAddKind};
use super::money::{format_date, money, signed_money};
use crate::models::{FinanceEntry, FinanceOverview, Member};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;

#[component]
pub fn FinanceOverviewPanel(year: RwSignal<i32>, current_member: Member) -> impl IntoView {
    let overview = Resource::new(
        move || year.get(),
        |year| async move { finance_overview(year).await },
    );

    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match overview.get() {
                Some(Ok(data)) => view! { <OverviewLoaded data year current_member=current_member.clone()/> }.into_any(),
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn OverviewLoaded(
    data: FinanceOverview,
    year: RwSignal<i32>,
    current_member: Member,
) -> impl IntoView {
    let years = data.years.clone();
    let mut gigs = Vec::new();
    let mut expenses = Vec::new();
    for entry in data.entries {
        match entry {
            FinanceEntry::Gig { .. } => gigs.push(entry),
            FinanceEntry::Expense { .. } => expenses.push(entry),
        }
    }
    view! {
        <div class="finance-toolbar">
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
                    {years.into_iter().map(|item| view! { <option value=item.to_string()>{item}</option> }).collect_view()}
                </select>
            </label>
        </div>
        <section class="card finance-summary" data-testid="finance-summary">
            <div>
                <p class="muted">{move || tr!("finance-result")}</p>
                <p class="finance-result" data-testid="finance-result">{money(data.result_cents)}</p>
            </div>
            <div>
                <p class="muted">{move || tr!("finance-income")}</p>
                <p class="finance-summary-amount finance-income">{money(data.income_cents)}</p>
            </div>
            <div>
                <p class="muted">{move || tr!("finance-expenses")}</p>
                <p class="finance-summary-amount">{money(data.expense_cents)}</p>
            </div>
        </section>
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
fn FinanceRow(entry: FinanceEntry) -> impl IntoView {
    match entry {
        FinanceEntry::Gig {
            id,
            name,
            date,
            fee_cents,
            deduction_cents,
        } => {
            let href = format!("/finance/gig/{id}");
            view! {
                <A href=href attr:class="finance-row" attr:data-testid="finance-gig-row">
                    <span>
                        <strong>{name}</strong>
                        <span class="muted">{format_date(date)}</span>
                    </span>
                    <span class="finance-amounts">
                        <span class="finance-income">{signed_money(fee_cents)}</span>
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
