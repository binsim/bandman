use super::detail::FinanceField;
use super::form::invalid_attr;
use super::gig_form::{
    GigErrorAt, GigFormStatus, current_errors, error_is, field_visible, gig_error_signal,
};
use crate::models::{FinancePerson, OpenExpense};
use leptos::prelude::*;
use leptos_fluent::tr;
use uuid::Uuid;

#[derive(Clone)]
pub(super) struct CostRow {
    pub key: usize,
    pub description: String,
    pub amount: String,
    pub paid_by: String,
}

fn repayment_invalid(
    status: GigFormStatus,
    repayments: RwSignal<Vec<(Uuid, String)>>,
    expense_id: Uuid,
) -> bool {
    if !field_visible(status, GigErrorAt::Repayment(expense_id)) && !status.submitted.get() {
        return false;
    }
    current_errors(status).iter().any(|(field, _)| match field {
        GigErrorAt::Repayment(id) => *id == expense_id,
        GigErrorAt::Repayments => repayments
            .get()
            .into_iter()
            .any(|(id, amount)| id == expense_id && !amount.trim().is_empty()),
        _ => false,
    })
}

fn repayment_error(
    status: GigFormStatus,
    repayments: RwSignal<Vec<(Uuid, String)>>,
    expense_id: Uuid,
) -> Option<String> {
    let errors = current_errors(status);
    if field_visible(status, GigErrorAt::Repayment(expense_id))
        && let Some((_, message)) = errors
            .iter()
            .find(|(field, _)| *field == GigErrorAt::Repayment(expense_id))
    {
        return Some(message.clone());
    }
    if status.submitted.get()
        && errors
            .iter()
            .any(|(field, _)| *field == GigErrorAt::Repayments)
        && repayments
            .get()
            .into_iter()
            .find(|(_, amount)| !amount.trim().is_empty())
            .is_some_and(|(id, _)| id == expense_id)
    {
        return errors
            .into_iter()
            .find(|(field, _)| *field == GigErrorAt::Repayments)
            .map(|(_, message)| message);
    }
    None
}

#[component]
pub(super) fn GigMemberShare(
    members_share: RwSignal<bool>,
    refresh_client_errors: Callback<()>,
) -> impl IntoView {
    view! {
        <label class="finance-share-option" data-testid="finance-member-shares">
            <input
                type="checkbox"
                data-testid="finance-members-share"
                prop:checked=move || members_share.get()
                on:change=move |event| {
                    members_share.set(event_target_checked(&event));
                    refresh_client_errors.run(());
                }
            />
            <span>
                <strong>{move || tr!("finance-member-shares")}</strong>
                <span class="muted">{move || tr!("finance-member-shares-hint")}</span>
            </span>
        </label>
    }
}

#[component]
pub(super) fn GigRepaymentFields(
    expenses: Vec<OpenExpense>,
    repayments: RwSignal<Vec<(Uuid, String)>>,
    status: GigFormStatus,
    mark_field: Callback<GigErrorAt>,
) -> impl IntoView {
    view! {
        <div class="finance-repayments" data-testid="finance-repayments">
            {expenses.into_iter().map(|expense| {
                let expense_id = expense.id;
                let open_cents = expense.open_cents;
                view! {
                    <label class="finance-repayment-row">
                        <span>
                            <strong>{expense.description}</strong>
                            <span class="muted">{expense.paid_by_name} " · " {move || tr!("finance-open-amount", {"amount" => super::money::money(open_cents)})}</span>
                        </span>
                        <FinanceField error=Signal::derive(move || repayment_error(status, repayments, expense_id))>
                            <input class="input" inputmode="decimal" data-testid="finance-repayment-amount"
                                aria-label=move || tr!("finance-amount")
                                aria-invalid=move || invalid_attr(repayment_invalid(status, repayments, expense_id))
                                placeholder=move || tr!("finance-amount")
                                prop:value=move || repayment_amount(repayments, expense_id)
                                on:input=move |event| {
                                    set_repayment(repayments, expense_id, event_target_value(&event));
                                    mark_field.run(GigErrorAt::Repayment(expense_id));
                                }
                                on:blur=move |_| mark_field.run(GigErrorAt::Repayment(expense_id))/>
                        </FinanceField>
                    </label>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
pub(super) fn GigCostFields(
    costs: RwSignal<Vec<CostRow>>,
    next_key: RwSignal<usize>,
    people: Vec<FinancePerson>,
    status: GigFormStatus,
    mark_field: Callback<GigErrorAt>,
    refresh_client_errors: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="finance-costs">
            <div class="finance-section-head">
                <h2>{move || tr!("finance-costs")}</h2>
                <button class="btn btn-ghost btn-sm" type="button" data-testid="finance-add-cost"
                    on:click=move |_| {
                        let key = next_key.get();
                        next_key.set(key + 1);
                        costs.update(|rows| rows.push(CostRow {
                            key,
                            description: String::new(),
                            amount: String::new(),
                            paid_by: String::new(),
                        }));
                        refresh_client_errors.run(());
                    }>
                    {move || tr!("finance-add-cost")}
                </button>
            </div>
            <For each=move || costs.get() key=|cost| cost.key children=move |cost| {
                let key = cost.key;
                let people = people.clone();
                view! {
                    <div class="finance-cost-row" data-testid="finance-cost-row">
                        <FinanceField error=gig_error_signal(status, GigErrorAt::CostDescription(key))>
                            <input class="input" data-testid="finance-cost-description" placeholder=move || tr!("finance-description")
                                aria-label=move || tr!("finance-description")
                                aria-invalid=move || invalid_attr(cost_invalid(status, GigErrorAt::CostDescription(key)))
                                prop:value=cost.description
                                on:input=move |event| {
                                    update_cost(costs, key, |row| row.description = event_target_value(&event));
                                    mark_field.run(GigErrorAt::CostDescription(key));
                                }
                                on:blur=move |_| mark_field.run(GigErrorAt::CostDescription(key))/>
                        </FinanceField>
                        <FinanceField error=gig_error_signal(status, GigErrorAt::CostAmount(key))>
                            <input class="input" data-testid="finance-cost-amount" inputmode="decimal" placeholder=move || tr!("finance-amount")
                                aria-label=move || tr!("finance-amount")
                                aria-invalid=move || invalid_attr(cost_invalid(status, GigErrorAt::CostAmount(key)))
                                prop:value=cost.amount
                                on:input=move |event| {
                                    update_cost(costs, key, |row| row.amount = event_target_value(&event));
                                    mark_field.run(GigErrorAt::CostAmount(key));
                                }
                                on:blur=move |_| mark_field.run(GigErrorAt::CostAmount(key))/>
                        </FinanceField>
                        <FinanceField error=gig_error_signal(status, GigErrorAt::Costs)>
                            <select class="select" data-testid="finance-cost-paid-by"
                                aria-label=move || tr!("finance-paid-by")
                                aria-invalid=move || invalid_attr(status.submitted.get() && error_is(status, GigErrorAt::Costs))
                                prop:value=cost.paid_by
                                on:change=move |event| {
                                    update_cost(costs, key, |row| row.paid_by = event_target_value(&event));
                                    refresh_client_errors.run(());
                                }>
                                <option value="">{move || tr!("finance-gbr-cash")}</option>
                                {people.into_iter().map(|person| view! {
                                    <option value=person.id.to_string()>{person.name}</option>
                                }).collect_view()}
                            </select>
                        </FinanceField>
                        <button class="btn btn-ghost btn-sm finance-cost-remove" type="button"
                            data-testid="finance-cost-remove"
                            aria-label=move || tr!("finance-remove-cost")
                            on:click=move |_| {
                                costs.update(|rows| rows.retain(|row| row.key != key));
                                refresh_client_errors.run(());
                            }>
                            "×"
                        </button>
                    </div>
                }
            }/>
        </div>
    }
}

fn cost_invalid(status: GigFormStatus, at: GigErrorAt) -> bool {
    error_is(status, at) || (status.submitted.get() && error_is(status, GigErrorAt::Costs))
}

fn update_cost(costs: RwSignal<Vec<CostRow>>, key: usize, update: impl FnOnce(&mut CostRow)) {
    costs.update(|rows| {
        if let Some(row) = rows.iter_mut().find(|row| row.key == key) {
            update(row);
        }
    });
}

fn repayment_amount(repayments: RwSignal<Vec<(Uuid, String)>>, expense_id: Uuid) -> String {
    repayments
        .get()
        .into_iter()
        .find(|(id, _)| *id == expense_id)
        .map(|(_, amount)| amount)
        .unwrap_or_default()
}

fn set_repayment(repayments: RwSignal<Vec<(Uuid, String)>>, expense_id: Uuid, amount: String) {
    repayments.update(|items| {
        if let Some(item) = items.iter_mut().find(|(id, _)| *id == expense_id) {
            item.1 = amount;
        }
    });
}
