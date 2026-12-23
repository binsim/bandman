use super::money::{money, parse_money, signed_money};
use crate::models::{GigClaim, OpenExpense};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use uuid::Uuid;

#[component]
pub fn OpenExpenses(expenses: Vec<OpenExpense>) -> impl IntoView {
    (!expenses.is_empty()).then(|| {
        view! {
            <section class="card finance-lines" data-testid="finance-gig-open-expenses">
                <h2>{move || tr!("finance-open-expenses")}</h2>
                <p class="muted">{move || tr!("finance-open-after-gig")}</p>
                {expenses.into_iter().map(|item| {
                    let href = format!("/finance/expense/{}", item.id);
                    view! {
                        <A href=href attr:class="finance-line-link" attr:data-testid="finance-gig-open-expense-row">
                            <span>
                                <strong>{item.description}</strong>
                                <span class="muted">{item.paid_by_name}</span>
                            </span>
                            <strong>{money(item.open_cents)}</strong>
                        </A>
                    }
                }).collect_view()}
            </section>
        }
    })
}

#[component]
pub fn ClaimGroup(
    title: String,
    test_id: &'static str,
    claims: Vec<GigClaim>,
    payouts: RwSignal<Vec<(Uuid, String)>>,
) -> impl IntoView {
    view! {
        <div class="finance-settlement-group" data-testid=test_id>
            <h3>{title}</h3>
            {claims.into_iter().map(|claim| view! { <ClaimRow claim payouts/> }).collect_view()}
        </div>
    }
}

#[component]
fn ClaimRow(claim: GigClaim, payouts: RwSignal<Vec<(Uuid, String)>>) -> impl IntoView {
    let member_id = claim.member_id;
    let paid = Memo::new(move |_| {
        payouts.with(|items| {
            items
                .iter()
                .find(|(id, _)| *id == member_id)
                .map(|(_, amount)| amount.clone())
                .unwrap_or_default()
        })
    });
    let open_cents = Memo::new({
        let due_cents = claim.due_cents;
        move |_| parse_money(&paid.get()).map(|paid_cents| due_cents - paid_cents)
    });

    view! {
        <div class="finance-settlement" data-testid="finance-claim-row">
            <h4>{claim.name}</h4>
            {(claim.claim_cents != 0 || claim.carry_cents == 0).then(|| view! {
                <p>
                    <span>{move || tr!("finance-share-calculated")}</span>
                    <strong>{money(claim.share_cents)}</strong>
                </p>
            })}
            {(claim.carry_cents != 0).then(|| view! {
                <p>
                    <span>{move || tr!("finance-carry")}</span>
                    <strong>{signed_money(claim.carry_cents)}</strong>
                </p>
            })}
            {(claim.repayment_share_cents > 0).then(|| view! {
                <p>
                    <span>{move || tr!("finance-expenses")}</span>
                    <strong>{signed_money(-claim.repayment_share_cents)}</strong>
                </p>
            })}
            {(claim.reimbursement_cents > 0).then(|| view! {
                <p>
                    <span>{move || tr!("finance-reimbursement")}</span>
                    <strong>{money(claim.reimbursement_cents)}</strong>
                </p>
            })}
            <p class="finance-line-total">
                <span>{move || tr!("finance-payout")}</span>
                <strong data-testid="finance-payout-due">{money(claim.due_cents)}</strong>
            </p>
            <label class="finance-payout-paid">
                <span>{move || tr!("finance-paid-out")}</span>
                <input class="input" inputmode="decimal" data-testid="finance-payout-amount"
                    prop:value=move || paid.get()
                    on:input=move |event| {
                        let value = event_target_value(&event);
                        payouts.update(|items| {
                            if let Some((_, amount)) = items.iter_mut().find(|(id, _)| *id == member_id) {
                                *amount = value;
                            }
                        });
                    }/>
            </label>
            {move || match open_cents.get() {
                Some(0) => view! { <p class="finance-settled" data-testid="finance-payout-settled">{tr!("finance-payout-settled")}</p> }.into_any(),
                Some(open) => view! {
                    <p class="finance-hint" data-testid="finance-payout-open">{tr!("finance-payout-open", {"amount" => money(open)})}</p>
                }.into_any(),
                None => ().into_any(),
            }}
        </div>
    }
}
