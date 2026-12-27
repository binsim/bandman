use super::money::{money, parse_money, signed_money};
use crate::models::{GigClaim, GigRepayment};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use uuid::Uuid;

#[component]
pub fn GbrPot(
    gbr_share_cents: i64,
    gbr_cents: i64,
    repayments: Vec<GigRepayment>,
) -> impl IntoView {
    view! {
        <div class="finance-statement-block">
            <table class="finance-statement-table">
                <tbody>
                    <tr>
                        <td>{move || tr!("finance-gbr-shares")}</td>
                        <td class="finance-amount">{move || money(gbr_share_cents)}</td>
                    </tr>
                    {repayments.into_iter().map(|item| {
                        let href = format!("/finance/expense/{}", item.expense_id);
                        view! {
                            <tr data-testid="finance-repayment-row">
                                <td>
                                    <A href=href attr:class="finance-statement-link finance-statement-party">
                                        <strong>{item.description}</strong>
                                        {" "}
                                        <span class="muted">{item.paid_by_name}</span>
                                    </A>
                                </td>
                                <td class="finance-amount">{move || signed_money(-item.amount_cents)}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
                <tfoot>
                    <tr class="finance-statement-total">
                        <td>{move || tr!("finance-in-gbr")}</td>
                        <td class="finance-amount">{move || money(gbr_cents)}</td>
                    </tr>
                </tfoot>
            </table>
        </div>
    }
}

#[component]
pub fn ClaimGroup(
    test_id: &'static str,
    claims: Vec<GigClaim>,
    payouts: RwSignal<Vec<(Uuid, String)>>,
) -> impl IntoView {
    view! {
        <div class="finance-person-list" data-testid=test_id>
            {claims.into_iter().map(|claim| view! { <ClaimSection claim payouts/> }).collect_view()}
        </div>
    }
}

#[component]
fn ClaimSection(claim: GigClaim, payouts: RwSignal<Vec<(Uuid, String)>>) -> impl IntoView {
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
    let show_share = claim.claim_cents != 0 || claim.carry_cents == 0;
    let input_id = format!("finance-payout-{member_id}");

    view! {
        <section class="finance-person" data-testid="finance-claim-row">
            <header>
                <h3>{claim.name}</h3>
            </header>
            <table class="finance-statement-table">
                <tbody>
                    {show_share.then(|| view! {
                        <tr>
                            <td>{move || tr!("finance-share-calculated")}</td>
                            <td class="finance-amount">{move || money(claim.share_cents)}</td>
                        </tr>
                    })}
                    {(claim.carry_cents != 0).then(|| view! {
                        <tr>
                            <td>{move || tr!("finance-carry")}</td>
                            <td class="finance-amount">{move || signed_money(claim.carry_cents)}</td>
                        </tr>
                    })}
                    {(claim.repayment_share_cents > 0).then(|| view! {
                        <tr>
                            <td>{move || tr!("finance-expenses")}</td>
                            <td class="finance-amount">{move || signed_money(-claim.repayment_share_cents)}</td>
                        </tr>
                    })}
                    {(claim.reimbursement_cents > 0).then(|| view! {
                        <tr>
                            <td>{move || tr!("finance-reimbursement")}</td>
                            <td class="finance-amount">{move || money(claim.reimbursement_cents)}</td>
                        </tr>
                    })}
                    {move || {
                        paid.get().trim().is_empty().then(|| {
                            view! {
                                <tr class="finance-statement-total">
                                    <td>{tr!("finance-sum")}</td>
                                    <td class="finance-amount" data-testid="finance-payout-due">{money(claim.due_cents)}</td>
                                </tr>
                            }
                        })
                    }}
                    <tr class="finance-statement-paid">
                        <td>
                            <div class="finance-payout-meta">
                                <label for=input_id.clone()>{move || tr!("finance-paid-out")}</label>
                                {move || match open_cents.get() {
                                    Some(0) => view! {
                                        <span class="finance-settled" data-testid="finance-payout-settled">{tr!("finance-payout-settled")}</span>
                                    }.into_any(),
                                    Some(open) => view! {
                                        <span class="finance-hint" data-testid="finance-payout-open">{tr!("finance-payout-open", {"amount" => money(open)})}</span>
                                    }.into_any(),
                                    None => ().into_any(),
                                }}
                            </div>
                        </td>
                        <td class="finance-amount">
                            <input class="input" id=input_id inputmode="decimal" data-testid="finance-payout-amount"
                                prop:value=move || paid.get()
                                on:input=move |event| {
                                    let value = event_target_value(&event);
                                    payouts.update(|items| {
                                        if let Some((_, amount)) = items.iter_mut().find(|(id, _)| *id == member_id) {
                                            *amount = value;
                                        }
                                    });
                                }/>
                        </td>
                    </tr>
                </tbody>
            </table>
        </section>
    }
}
