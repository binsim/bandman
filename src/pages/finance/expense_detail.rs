use super::api::{finance_delete_expense, finance_expense};
use super::detail::{FinanceDetailHeader, finance_route_id};
use super::money::{format_date, money};
use crate::components::confirm_dialog::ConfirmDeleteDialog;
use crate::models::ExpenseDetail;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseDetailPage() -> impl IntoView {
    let expense_id = finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match expense_id.get() {
                Some(id) => view! { <ExpenseDetailLoader expense_id=id/> }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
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
                Some(Err(error)) => super::detail::finance_fetch_view(error),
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
        0.0
    } else {
        repaid as f64 * 100.0 / detail.amount_cents as f64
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
            <FinanceDetailHeader
                title=detail.description.clone()
                date=detail.spent_on
                edit_href=format!("/finance/expense/{expense_id}/edit")
                edit_test_id="finance-edit-expense"
                delete_test_id="finance-delete-expense"
                delete_disabled=delete_locked
                on_delete=Callback::new(move |_| confirming.set(true))
            />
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
            <ConfirmDeleteDialog
                open=confirming
                pending
                title=Signal::derive(move || tr!("finance-delete-expense-title"))
                message=Signal::derive({
                    let name = detail.description.clone();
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
