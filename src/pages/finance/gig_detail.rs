use super::api::{finance_delete_gig, finance_gig, finance_save_gig_payouts};
use super::detail::FinanceDeleteDialog;
use super::detail::{
    FinanceDetailHeader, FinanceFormError, finance_error_message, spawn_finance_delete_to,
};
use super::form::{FinanceIdPage, finance_resource_view};
use super::gig_settlement::{ClaimGroup, GbrPot};
use super::money::{input_amount, money, parse_money, signed_money};
use crate::models::{GigCost, GigDetail, GigPayoutDraft};
use leptos::prelude::*;
use leptos_fluent::tr;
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
    let gig_id = detail.id;
    let costs = detail.costs.clone();
    let repayments = detail.repayments.clone();
    let fee_cents = detail.fee_cents;
    let gbr_claims = detail
        .claims
        .iter()
        .filter(|claim| claim.is_partner)
        .cloned()
        .collect::<Vec<_>>();
    let member_claims = detail
        .claims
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
    let unpaid = detail.claims.iter().any(|claim| claim.paid_cents.is_none());
    let (status_key, status_class) = if fee_cents.is_none() {
        ("finance-fee-missing", "finance-hint")
    } else if unpaid {
        ("finance-unpaid", "finance-hint")
    } else {
        ("finance-payout-settled", "finance-settled")
    };
    let has_members = !member_claims.is_empty();
    let payouts = RwSignal::new(
        detail
            .claims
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
        <section class="finance-detail finance-gig-detail" data-testid="finance-gig-detail">
            <FinanceDetailHeader
                title=detail.name.clone()
                date=detail.played_on
                edit_href=format!("/finance/gig/{gig_id}/edit")
                edit_test_id="finance-edit-gig"
                delete_test_id="finance-delete-gig"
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
                                    <ClaimGroup test_id="finance-claims-gbr" claims=gbr_claims payouts/>
                                </section>
                            </div>
                            {has_members.then(|| view! {
                                <section class="card finance-statement finance-gig-members" data-testid="finance-gig-members">
                                    <header>
                                        <h2>{move || tr!("finance-claims-members")}</h2>
                                        <strong>{move || money(member_share_cents)}</strong>
                                    </header>
                                    <ClaimGroup test_id="finance-claims-members" claims=member_claims payouts/>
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
                name=detail.name.clone()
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
