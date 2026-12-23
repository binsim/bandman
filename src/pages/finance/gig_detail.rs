use super::api::{finance_delete_gig, finance_gig, finance_save_gig_payouts};
use super::confirm::FinanceDeleteDialog;
use super::money::{format_date, input_amount, money, parse_money, signed_money};
use crate::models::{GigClaim, GigDetail, GigPayoutDraft, Member};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};
use uuid::Uuid;

#[component]
pub fn FinanceGigDetailPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let params = use_params_map();
    let gig_id = Memo::new(move |_| {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    });
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match (member.get().flatten(), gig_id.get()) {
                (Some(member), Some(id)) if member.role.can_access_finance() => {
                    view! { <GigDetailLoader gig_id=id/> }.into_any()
                }
                _ => view! { <super::FinanceAccessDenied/> }.into_any(),
            }}
        </Suspense>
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
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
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
    let sum_cents =
        fee_cents.unwrap_or(0) - costs.iter().map(|cost| cost.amount_cents).sum::<i64>();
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
        <section class="finance-detail" data-testid="finance-gig-detail">
            <a class="finance-back" href="/finance">{move || tr!("finance-back")}</a>
            <div class="finance-detail-header">
                <div>
                    <h1>{detail.name.clone()}</h1>
                    <p class="muted">{format_date(detail.played_on)}</p>
                </div>
                <div class="finance-detail-actions">
                    <a class="btn btn-ghost" href=format!("/finance/gig/{gig_id}/edit") data-testid="finance-edit-gig">
                        {move || tr!("finance-edit")}
                    </a>
                    <button class="btn btn-ghost btn-danger" type="button" data-testid="finance-delete-gig"
                        on:click=move |_| confirming.set(true)>
                        {move || tr!("finance-delete")}
                    </button>
                </div>
            </div>
            {if let Some(fee_cents) = fee_cents {
                view! {
                    <section class="card finance-lines" data-testid="finance-gig-summary">
                        <p class="finance-line-total">
                            <span>{move || tr!("finance-fee")}</span>
                            <strong class="finance-income">{signed_money(fee_cents)}</strong>
                        </p>
                        {costs.into_iter().map(|cost| view! {
                            <p>
                                <span>
                                    <strong>{cost.description}</strong>
                                    <span class="muted">{cost.paid_by_name.unwrap_or_else(|| tr!("finance-gbr-cash"))}</span>
                                </span>
                                <strong>{signed_money(-cost.amount_cents)}</strong>
                            </p>
                        }).collect_view()}
                        <p class="finance-line-total">
                            <span>{move || tr!("finance-sum")}</span>
                            <strong>{money(sum_cents)}</strong>
                        </p>
                    </section>
                    {(!repayments.is_empty()).then(|| {
                        view! {
                            <section class="card finance-lines">
                                <h2>{move || tr!("finance-expenses")}</h2>
                                <p class="muted">{move || tr!("finance-gbr-only")}</p>
                                {repayments.into_iter().map(|item| {
                                    let href = format!("/finance/expense/{}", item.expense_id);
                                    view! {
                                        <A href=href attr:class="finance-line-link" attr:data-testid="finance-repayment-row">
                                            <span>
                                                <strong>{item.description}</strong>
                                                <span class="muted">{tr!("finance-repayment-line", {"name" => item.paid_by_name})}</span>
                                            </span>
                                            <strong>{signed_money(-item.amount_cents)}</strong>
                                        </A>
                                    }
                                }).collect_view()}
                            </section>
                        }
                    })}
                    <section class="card finance-settlements" data-testid="finance-claims">
                        <h2>{move || tr!("finance-claims")}</h2>
                        {detail.claims.iter().map(|claim| view! { <ClaimRow claim=claim.clone() payouts/> }).collect_view()}
                        <div class="finance-form-actions">
                            <button class="btn btn-primary" type="button" data-testid="finance-save-payouts"
                                disabled=move || pending.get()
                                on:click=save_payouts>
                                {move || tr!("finance-save-payouts")}
                            </button>
                        </div>
                    </section>
                }.into_any()
            } else {
                view! {
                    <section class="card finance-lines" data-testid="finance-gig-planned">
                        <p class="finance-hint">{move || tr!("finance-fee-missing")}</p>
                        <p class="muted">{move || tr!("finance-settlement-later")}</p>
                    </section>
                }.into_any()
            }}
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <FinanceDeleteDialog
                open=confirming
                pending
                title=Signal::derive(move || tr!("finance-delete-gig-title"))
                message=Signal::derive({
                    let name = detail.name.clone();
                    move || tr!("finance-delete-confirm", {"name" => name.clone()})
                })
                on_confirm=delete
            />
        </section>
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
            <h3>{claim.name}</h3>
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
