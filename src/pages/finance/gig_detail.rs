use super::api::{finance_delete_gig, finance_gig, finance_save_gig_payouts};
use super::detail::FinanceDeleteDialog;
use super::detail::{
    FinanceDetailHeader, FinanceFormError, GIG_SHELL, finance_error_message,
    spawn_finance_delete_to,
};
use super::form::{FinanceIdPage, finance_resource_view};
use super::money::{input_amount, money, parse_money, signed_money};
use crate::models::{GigClaim, GigCost, GigDetail, GigPayoutDraft, GigRepayment};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceGigDetailPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! { <GigDetailLoader gig_id=id/> }.into_any())/>
    }
}

#[component]
fn GigDetailLoader(gig_id: Uuid) -> impl IntoView {
    let version = RwSignal::new(0);
    let gig = Resource::new(
        move || (gig_id, version.get()),
        |(id, _)| async move { finance_gig(id).await },
    );
    view! {
        <Transition fallback=|| view! { <super::detail::FinanceDetailLoading/> }>
            {move || finance_resource_view(gig.get(), |detail| view! { <GigDetailView detail version/> }.into_any())}
        </Transition>
    }
}

#[component]
fn GigDetailView(detail: GigDetail, version: RwSignal<i32>) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let delete_pending = RwSignal::new(false);
    let delete_error = RwSignal::new(Option::<String>::None);
    let GigDetail {
        id: gig_id,
        name,
        played_on,
        fee_cents,
        costs,
        repayments,
        claims,
    } = detail;
    let gbr_claims = claims
        .iter()
        .filter(|claim| claim.is_partner)
        .cloned()
        .collect::<Vec<_>>();
    let member_claims = claims
        .iter()
        .filter(|claim| !claim.is_partner)
        .cloned()
        .collect::<Vec<_>>();
    let cost_cents = costs.iter().map(|cost| cost.amount_cents).sum::<i64>();
    let sum_cents = fee_cents.unwrap_or(0) - cost_cents;
    let member_share_cents = member_claims
        .iter()
        .map(|claim| claim.share_cents)
        .sum::<i64>();
    let gbr_share_cents = gbr_claims
        .iter()
        .map(|claim| claim.share_cents)
        .sum::<i64>();
    let repayment_cents = repayments.iter().map(|item| item.amount_cents).sum::<i64>();
    let gbr_cents = gbr_share_cents - repayment_cents;
    let unpaid = claims.iter().any(|claim| claim.paid_cents.is_none());
    let (status_key, status_class) = if fee_cents.is_none() {
        ("finance-fee-missing", "finance-hint")
    } else if unpaid {
        ("finance-unpaid", "finance-hint")
    } else {
        ("finance-payout-settled", "finance-settled")
    };
    let has_members = !member_claims.is_empty();
    let payouts = RwSignal::new(
        claims
            .iter()
            .map(|claim| {
                (
                    claim.member_id,
                    claim.paid_cents.map(input_amount).unwrap_or_default(),
                )
            })
            .collect::<Vec<_>>(),
    );
    let navigate = use_navigate();
    let delete = Callback::new({
        let navigate = navigate.clone();
        move |_| {
            spawn_finance_delete_to(
                delete_pending,
                delete_error,
                navigate.clone(),
                "/finance",
                move || finance_delete_gig(gig_id),
            );
        }
    });
    let save_payouts = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let mut drafts = Vec::new();
        for (member_id, amount) in payouts.get() {
            if amount.trim().is_empty() {
                continue;
            }
            let Some(amount_cents) = parse_money(&amount) else {
                error.set(Some(tr!("finance-invalid-amount")));
                return;
            };
            if amount_cents < 0 {
                error.set(Some(tr!("finance-error-payout-negative")));
                return;
            }
            drafts.push(GigPayoutDraft {
                member_id,
                amount_cents,
            });
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match finance_save_gig_payouts(gig_id, drafts).await {
                Ok(()) => version.update(|value| *value += 1),
                Err(message) => error.set(Some(finance_error_message(message))),
            }
            pending.set(false);
        });
    };

    view! {
        <section class=GIG_SHELL data-testid="finance-gig-detail">
            <FinanceDetailHeader
                title=name.clone()
                date=played_on
                edit_href=format!("/finance/gig/{gig_id}/edit")
                edit_test_id="finance-edit-gig"
                delete_test_id="finance-delete-gig"
                back_href="/finance".to_string()
                back_label_key="finance-back-to-overview"
                payer_name=None
                status_key=status_key
                status_class=status_class
                on_delete=Callback::new(move |_| {
                    delete_error.set(None);
                    confirming.set(true);
                })
            />
            {if let Some(fee_cents) = fee_cents {
                view! {
                    <GigFeeSummary fee_cents costs=costs.clone() sum_cents/>
                    <form class="finance-form" on:submit=save_payouts>
                        <fieldset class="finance-form-fields" disabled=move || pending.get()>
                        <div
                            class=if has_members { "finance-gig-split has-members" } else { "finance-gig-split" }
                            data-testid="finance-claims"
                        >
                            <div class="finance-gig-gbr" data-testid="finance-gig-gbr">
                                <section class="card finance-statement">
                                    <header>
                                        <h2>{move || tr!("finance-claims-gbr")}</h2>
                                    </header>
                                    <GbrPot gbr_share_cents gbr_cents repayments/>
                                </section>
                                <section class="card finance-statement" data-testid="finance-gig-payouts">
                                    <header>
                                        <h2>{move || tr!("finance-payouts")}</h2>
                                    </header>
                                    <div class="finance-person-list" data-testid="finance-claims-gbr">
                                        {gbr_claims.into_iter().map(|claim| view! { <ClaimSection claim payouts/> }).collect_view()}
                                    </div>
                                </section>
                            </div>
                            {has_members.then(|| view! {
                                <section class="card finance-statement finance-gig-members" data-testid="finance-gig-members">
                                    <header>
                                        <h2>{move || tr!("finance-claims-members")}</h2>
                                        <strong>{move || money(member_share_cents)}</strong>
                                    </header>
                                    <div class="finance-person-list" data-testid="finance-claims-members">
                                        {member_claims.into_iter().map(|claim| view! { <ClaimSection claim payouts/> }).collect_view()}
                                    </div>
                                </section>
                            })}
                        </div>
                        </fieldset>
                        <div class="finance-form-actions">
                            <FinanceFormError error/>
                            <button class="btn btn-primary" type="submit" data-testid="finance-save-payouts"
                                disabled=move || pending.get()>
                                {move || if pending.get() { tr!("finance-saving") } else { tr!("finance-save-payouts") }}
                            </button>
                        </div>
                    </form>
                }.into_any()
            } else {
                view! {
                    <section class="card finance-statement" data-testid="finance-gig-planned">
                        <p class="finance-hint">{move || tr!("finance-fee-missing")}</p>
                        <p class="muted">{move || tr!("finance-settlement-later")}</p>
                        {(!costs.is_empty()).then(|| view! {
                            <table class="finance-statement-table">
                                <tbody>
                                    <GigCostRows costs/>
                                </tbody>
                            </table>
                        })}
                    </section>
                }.into_any()
            }}
            <FinanceDeleteDialog
                open=confirming
                pending=delete_pending
                error=delete_error
                name=name.clone()
                title_key="finance-delete-gig-title"
                on_confirm=delete
            />
        </section>
    }
}

#[component]
fn GigFeeSummary(fee_cents: i64, costs: Vec<GigCost>, sum_cents: i64) -> impl IntoView {
    view! {
        <section class="card finance-statement" data-testid="finance-gig-summary">
            <table class="finance-statement-table">
                <tbody>
                    <tr>
                        <td>{move || tr!("finance-fee")}</td>
                        <td class="finance-amount finance-income">{move || signed_money(fee_cents)}</td>
                    </tr>
                    <GigCostRows costs/>
                </tbody>
                <tfoot>
                    <tr class="finance-statement-total">
                        <td>{move || tr!("finance-sum")}</td>
                        <td class="finance-amount">{move || money(sum_cents)}</td>
                    </tr>
                </tfoot>
            </table>
        </section>
    }
}

#[component]
fn GigCostRows(costs: Vec<GigCost>) -> impl IntoView {
    costs
        .into_iter()
        .map(|cost| {
            view! {
                <tr>
                    <td>
                        <span class="finance-statement-party">
                            <strong>{cost.description}</strong>
                            {" "}
                            <span class="muted">{cost.paid_by_name}</span>
                        </span>
                    </td>
                    <td class="finance-amount">{move || signed_money(-cost.amount_cents)}</td>
                </tr>
            }
        })
        .collect_view()
}

#[component]
fn GbrPot(gbr_share_cents: i64, gbr_cents: i64, repayments: Vec<GigRepayment>) -> impl IntoView {
    view! {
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
