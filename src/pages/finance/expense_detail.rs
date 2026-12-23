use super::api::{finance_delete_expense, finance_expense};
use super::confirm::FinanceDeleteDialog;
use super::money::{format_date, money};
use crate::models::{ExpenseDetail, Member};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};
use uuid::Uuid;

#[component]
pub fn FinanceExpenseDetailPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let params = use_params_map();
    let expense_id = Memo::new(move |_| {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    });
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match (member.get().flatten(), expense_id.get()) {
                (Some(member), Some(id)) if member.role.can_access_finance() => {
                    view! { <ExpenseDetailLoader expense_id=id/> }.into_any()
                }
                (Some(_), _) | (None, _) => view! { <super::FinanceAccessDenied/> }.into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn ExpenseDetailLoader(expense_id: Uuid) -> impl IntoView {
    let expense = Resource::new(
        move || expense_id,
        |id| async move { finance_expense(id).await },
    );
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match expense.get() {
                Some(Ok(detail)) => view! { <ExpenseDetailView detail/> }.into_any(),
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn ExpenseDetailView(detail: ExpenseDetail) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let expense_id = detail.id;
    let repaid = detail.repaid_cents;
    let open = detail.amount_cents - detail.repaid_cents;
    let delete_locked = repaid > 0;
    let progress = if detail.amount_cents <= 0 {
        0
    } else {
        repaid * 100 / detail.amount_cents
    };
    let navigate = use_navigate();
    let delete = Callback::new(move |_| {
        pending.set(true);
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match finance_delete_expense(expense_id).await {
                Ok(()) => navigate("/finance", Default::default()),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
            confirming.set(false);
        });
    });

    view! {
        <section class="finance-detail" data-testid="finance-expense-detail">
            <a class="finance-back" href="/finance">{move || tr!("finance-back")}</a>
            <div class="finance-detail-header">
                <div>
                    <h1>{detail.description.clone()}</h1>
                    <p class="muted">{format_date(detail.spent_on)}</p>
                </div>
                <div class="finance-detail-actions">
                    <a class="btn btn-ghost" href=format!("/finance/expense/{expense_id}/edit") data-testid="finance-edit-expense">
                        {move || tr!("finance-edit")}
                    </a>
                    <button class="btn btn-ghost btn-danger" type="button" data-testid="finance-delete-expense"
                        disabled=delete_locked
                        on:click=move |_| confirming.set(true)>
                        {move || tr!("finance-delete")}
                    </button>
                </div>
            </div>
            <section class="card finance-expense-summary">
                <p class="muted">{move || tr!("finance-amount")}</p>
                <p class="finance-result">{money(detail.amount_cents)}</p>
                <p class="finance-paid-by">
                    <span class="muted">{move || tr!("finance-paid-by")}</span>
                    <strong>{detail.paid_by_name.clone()}</strong>
                </p>
                <div
                    class="finance-progress"
                    role="progressbar"
                    aria-valuemin="0"
                    aria-valuemax=detail.amount_cents
                    aria-valuenow=repaid
                >
                    <span style=format!("width: {progress}%")></span>
                </div>
                <p class="muted" data-testid="finance-progress-text">{tr!("finance-progress", {"repaid" => money(repaid), "amount" => money(detail.amount_cents)})}</p>
                {if open > 0 {
                    view! { <p class="finance-hint" data-testid="finance-open-hint">{tr!("finance-open-amount", {"amount" => money(open)})}</p> }.into_any()
                } else {
                    view! { <p class="finance-settled">{move || tr!("finance-fully-repaid")}</p> }.into_any()
                }}
                {delete_locked.then(|| view! {
                    <p class="muted">{move || tr!("finance-delete-locked")}</p>
                })}
            </section>
            <section class="card finance-lines">
                <h2>{move || tr!("finance-repayments")}</h2>
                {if detail.repayments.is_empty() {
                    view! { <p class="muted">{move || tr!("finance-no-repayments")}</p> }.into_any()
                } else {
                    detail.repayments.into_iter().map(|item| {
                        let href = format!("/finance/gig/{}", item.gig_id);
                        view! {
                            <A href=href attr:class="finance-line-link">
                                <span>
                                    <strong>{item.gig_name}</strong>
                                    <span class="muted">{format_date(item.played_on)}</span>
                                </span>
                                <strong>{money(item.amount_cents)}</strong>
                            </A>
                        }
                    }).collect_view().into_any()
                }}
            </section>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <FinanceDeleteDialog
                open=confirming
                pending
                title=Signal::derive(move || tr!("finance-delete-expense-title"))
                message=Signal::derive({
                    let name = detail.description.clone();
                    move || tr!("finance-delete-confirm", {"name" => name.clone()})
                })
                on_confirm=delete
            />
        </section>
    }
}
