use super::api::{finance_delete_gig, finance_gig, finance_save_gig_payouts};
use super::detail::{FinanceDetailHeader, finance_route_id};
use super::gig_settlement::{ClaimGroup, OpenExpenses};
use super::money::{input_amount, money, parse_money, signed_money};
use crate::components::confirm_dialog::ConfirmDeleteDialog;
use crate::models::{GigDetail, GigPayoutDraft};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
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
    let open_expenses = detail.open_expenses.clone();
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
            <FinanceDetailHeader
                title=detail.name.clone()
                date=detail.played_on
                edit_href=format!("/finance/gig/{gig_id}/edit")
                edit_test_id="finance-edit-gig"
                delete_test_id="finance-delete-gig"
                delete_disabled=false
                on_delete=Callback::new(move |_| confirming.set(true))
            />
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
                    <OpenExpenses expenses=open_expenses.clone()/>
                    <section class="card finance-settlements" data-testid="finance-claims">
                        <h2>{move || tr!("finance-claims")}</h2>
                        <ClaimGroup title=tr!("finance-claims-gbr") test_id="finance-claims-gbr" claims=gbr_claims payouts/>
                        {(!member_claims.is_empty()).then(|| view! {
                            <ClaimGroup title=tr!("finance-claims-members") test_id="finance-claims-members" claims=member_claims payouts/>
                        })}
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
                    <OpenExpenses expenses=open_expenses/>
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
