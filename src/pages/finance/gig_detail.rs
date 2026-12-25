use super::api::{finance_delete_gig, finance_gig, finance_save_gig_payouts};
use super::detail::{FinanceDetailHeader, finance_route_id};
use super::gig_settlement::{ClaimGroup, GbrPot};
use super::money::{input_amount, money, parse_money, signed_money};
use crate::components::confirm_dialog::ConfirmDeleteDialog;
use crate::models::{GigCost, GigDetail, GigPayoutDraft};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceGigDetailPage() -> impl IntoView {
    let gig_id = finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match gig_id.get() {
                Some(id) => view! { <GigDetailLoader gig_id=id/> }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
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
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match gig.get() {
                Some(Ok(detail)) => view! { <GigDetailView detail version/> }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn GigDetailView(detail: GigDetail, version: RwSignal<i32>) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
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
    let delete = Callback::new(move |_| {
        pending.set(true);
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match finance_delete_gig(gig_id).await {
                Ok(()) => navigate("/finance", Default::default()),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
            confirming.set(false);
        });
    });
    let save_payouts = move |_| {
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
                error.set(Some(tr!("finance-invalid-amount")));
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
                Err(message) => error.set(Some(message.to_string())),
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
                delete_disabled=false
                status_key=status_key
                status_class=status_class
                on_delete=Callback::new(move |_| confirming.set(true))
            />
            {if let Some(fee_cents) = fee_cents {
                view! {
                    <GigFeeSummary fee_cents costs=costs.clone() sum_cents/>
                    <div
                        class=if has_members { "finance-gig-split has-members" } else { "finance-gig-split" }
                        data-testid="finance-claims"
                    >
                        <section class="card finance-statement" data-testid="finance-gig-gbr">
                            <header>
                                <h2>{move || tr!("finance-claims-gbr")}</h2>
                            </header>
                            <section class="finance-subsection">
                                <GbrPot gbr_share_cents gbr_cents repayments/>
                            </section>
                            <section class="finance-subsection">
                                <header>
                                    <h3>{move || tr!("finance-payouts")}</h3>
                                </header>
                                <ClaimGroup test_id="finance-claims-gbr" claims=gbr_claims payouts/>
                            </section>
                        </section>
                        {has_members.then(|| view! {
                            <section class="card finance-statement finance-gig-members" data-testid="finance-gig-members">
                                <header>
                                    <h2>{move || tr!("finance-claims-members")}</h2>
                                    <strong>{money(member_share_cents)}</strong>
                                </header>
                                <ClaimGroup test_id="finance-claims-members" claims=member_claims payouts/>
                            </section>
                        })}
                    </div>
                    <div class="finance-form-actions">
                        <button class="btn btn-primary" type="button" data-testid="finance-save-payouts"
                            disabled=move || pending.get()
                            on:click=save_payouts>
                            {move || tr!("finance-save-payouts")}
                        </button>
                    </div>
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
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <ConfirmDeleteDialog
                open=confirming
                pending
                title=Signal::derive(move || tr!("finance-delete-gig-title"))
                message=Signal::derive({
                    let name = detail.name.clone();
                    move || tr!("finance-delete-confirm", {"name" => name.clone()})
                })
                on_confirm=delete
                dialog_test_id="finance-delete-dialog"
                confirm_test_id="finance-confirm-delete"
                cancel_test_id="finance-cancel-delete"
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
                        <td class="finance-amount finance-income">{signed_money(fee_cents)}</td>
                    </tr>
                    <GigCostRows costs/>
                </tbody>
                <tfoot>
                    <tr class="finance-statement-total">
                        <td>{move || tr!("finance-sum")}</td>
                        <td class="finance-amount">{money(sum_cents)}</td>
                    </tr>
                </tfoot>
            </table>
        </section>
    }
}

#[component]
fn GigCostRows(costs: Vec<GigCost>) -> impl IntoView {
    costs.into_iter().map(|cost| view! {
        <tr>
            <td>
                <span class="finance-statement-party">
                    <strong>{cost.description}</strong>
                    {" "}
                    <span class="muted">{cost.paid_by_name.unwrap_or_else(|| tr!("finance-gbr-cash"))}</span>
                </span>
            </td>
            <td class="finance-amount">{signed_money(-cost.amount_cents)}</td>
        </tr>
    }).collect_view()
}
