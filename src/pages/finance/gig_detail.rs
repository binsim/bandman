use super::api::{finance_delete_gig, finance_gig};
use super::confirm::FinanceDeleteDialog;
use super::money::{format_date, money, signed_money};
use crate::models::{GigClaim, GigDetail, Member};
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
    let gig = Resource::new(move || gig_id, |id| async move { finance_gig(id).await });
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match gig.get() {
                Some(Ok(detail)) => view! { <GigDetailView detail/> }.into_any(),
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn GigDetailView(detail: GigDetail) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let gig_id = detail.id;
    let cost_total: i64 = detail.costs.iter().map(|cost| cost.amount_cents).sum();
    let repayment_total: i64 = detail.repayments.iter().map(|item| item.amount_cents).sum();
    let member_total = detail.member_share_cents * detail.member_ids.len() as i64;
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
            <section class="card finance-lines">
                <p class="finance-line-total">
                    <span>{move || tr!("finance-fee")}</span>
                    <strong class="finance-income">{signed_money(detail.fee_cents)}</strong>
                </p>
                {(cost_total > 0).then(|| view! {
                    <p>
                        <span>{move || tr!("finance-costs")}</span>
                        <strong>{signed_money(-cost_total)}</strong>
                    </p>
                })}
                {(member_total > 0).then(|| view! {
                    <p>
                        <span>{move || tr!("finance-member-shares-total")}</span>
                        <strong>{signed_money(-member_total)}</strong>
                    </p>
                })}
                {(repayment_total > 0).then(|| view! {
                    <p>
                        <span>{move || tr!("finance-repayments")}</span>
                        <strong>{signed_money(-repayment_total)}</strong>
                    </p>
                })}
            </section>
            {(!detail.costs.is_empty()).then(|| {
                let costs = detail.costs.clone();
                view! {
                    <section class="card finance-lines">
                        <h2>{move || tr!("finance-costs")}</h2>
                        {costs.into_iter().map(|cost| view! {
                            <p>
                                <span>
                                    <strong>{cost.description}</strong>
                                    <span class="muted">{cost.paid_by_name.unwrap_or_else(|| tr!("finance-gbr-cash"))}</span>
                                </span>
                                <strong>{signed_money(-cost.amount_cents)}</strong>
                            </p>
                        }).collect_view()}
                    </section>
                }
            })}
            {(!detail.repayments.is_empty()).then(|| {
                let repayments = detail.repayments.clone();
                view! {
                    <section class="card finance-lines">
                        <h2>{move || tr!("finance-repayments")}</h2>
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
            <section class="card finance-lines" data-testid="finance-claims">
                <h2>{move || tr!("finance-claims")}</h2>
                {detail.claims.iter().map(|claim| view! { <ClaimRow claim=claim.clone()/> }).collect_view()}
            </section>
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
fn ClaimRow(claim: GigClaim) -> impl IntoView {
    let show_share = claim.reimbursement_cents > 0 && claim.share_cents > 0;
    let show_reimbursement = claim.reimbursement_cents > 0;

    view! {
        <p data-testid="finance-claim-row">
            <span>
                <strong>{claim.name}</strong>
                {show_share.then(|| view! {
                    <span class="muted">{tr!("finance-share-only", {"amount" => money(claim.share_cents)})}</span>
                })}
                {show_reimbursement.then(|| view! {
                    <span class="muted">{tr!("finance-reimbursement-only", {"amount" => money(claim.reimbursement_cents)})}</span>
                })}
            </span>
            <strong>{money(claim.claim_cents)}</strong>
        </p>
    }
}
