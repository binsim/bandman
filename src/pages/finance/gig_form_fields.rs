use super::detail::FinanceField;
use super::form::{field_error_is, field_error_signal, field_visible, invalid_attr};
use super::gig_form::{GigErrorAt, GigFormStatus};
use crate::components::icons::TrashIcon;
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
    field_error_is(status, GigErrorAt::Repayment(expense_id))
        || (status.submitted.get()
            && field_error_is(status, GigErrorAt::Repayments)
            && repayments.with(|items| {
                items
                    .iter()
                    .any(|(id, amount)| *id == expense_id && !amount.trim().is_empty())
            }))
}

fn repayment_error(
    status: GigFormStatus,
    repayments: RwSignal<Vec<(Uuid, String)>>,
    expense_id: Uuid,
) -> Option<String> {
    if field_visible(status, GigErrorAt::Repayment(expense_id))
        && let Some(message) = field_error_signal(status, GigErrorAt::Repayment(expense_id)).get()
    {
        return Some(message);
    }
    if status.submitted.get()
        && repayments.with(|items| {
            items
                .iter()
                .find(|(_, amount)| !amount.trim().is_empty())
                .is_some_and(|(id, _)| *id == expense_id)
        })
    {
        return field_error_signal(status, GigErrorAt::Repayments).get();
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
    mark: Callback<GigErrorAt>,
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
                            <span class="field-label">{move || tr!("finance-amount")}</span>
                            <input class="input" inputmode="decimal" data-testid="finance-repayment-amount"
                                aria-label=move || tr!("finance-amount")
                                aria-invalid=move || invalid_attr(repayment_invalid(status, repayments, expense_id))
                                prop:value=move || repayment_amount(repayments, expense_id)
                                on:input=move |event| {
                                    set_repayment(repayments, expense_id, event_target_value(&event));
                                    mark.run(GigErrorAt::Repayment(expense_id));
                                }
                                on:blur=move |_| mark.run(GigErrorAt::Repayment(expense_id))/>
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
    default_paid_by: String,
    status: GigFormStatus,
    mark: Callback<GigErrorAt>,
    refresh_client_errors: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="finance-costs">
            <div class="finance-section-head">
                <h2>{move || tr!("finance-costs")}</h2>
                <button class="btn btn-ghost btn-sm" type="button" data-testid="finance-add-cost"
                    on:click={
                        let default_paid_by = default_paid_by.clone();
                        move |_| {
                            let key = next_key.get();
                            next_key.set(key + 1);
                            costs.update(|rows| {
                                rows.push(CostRow {
                                    key,
                                    description: String::new(),
                                    amount: String::new(),
                                    paid_by: default_paid_by.clone(),
                                })
                            });
                            refresh_client_errors.run(());
                        }
                    }>
                    {move || tr!("finance-add-cost")}
                </button>
            </div>
            {move || (!costs.get().is_empty()).then(|| view! {
                <div class="finance-cost-head" aria-hidden="true">
                    <span>{move || tr!("finance-description")}</span>
                    <span>{move || tr!("finance-amount")}</span>
                    <span>{move || tr!("finance-paid-by")}</span>
                </div>
            })}
            <For each=move || costs.get() key=|cost| cost.key children=move |cost| {
                let key = cost.key;
                let people = people.clone();
                view! {
                    <div class="finance-cost-row" data-testid="finance-cost-row">
                        <FinanceField error=field_error_signal(status, GigErrorAt::CostDescription(key))>
                            <label class="field">
                                <span class="field-label">{move || tr!("finance-description")}</span>
                                <input class="input" data-testid="finance-cost-description"
                                    aria-invalid=move || invalid_attr(cost_invalid(status, GigErrorAt::CostDescription(key)))
                                    prop:value=cost.description
                                    on:input=move |event| {
                                        update_cost(costs, key, |row| row.description = event_target_value(&event));
                                        mark.run(GigErrorAt::CostDescription(key));
                                    }
                                    on:blur=move |_| mark.run(GigErrorAt::CostDescription(key))/>
                            </label>
                        </FinanceField>
                        <FinanceField error=field_error_signal(status, GigErrorAt::CostAmount(key))>
                            <label class="field">
                                <span class="field-label">{move || tr!("finance-amount")}</span>
                                <input class="input" data-testid="finance-cost-amount" inputmode="decimal"
                                    aria-invalid=move || invalid_attr(cost_invalid(status, GigErrorAt::CostAmount(key)))
                                    prop:value=cost.amount
                                    on:input=move |event| {
                                        update_cost(costs, key, |row| row.amount = event_target_value(&event));
                                        mark.run(GigErrorAt::CostAmount(key));
                                    }
                                    on:blur=move |_| mark.run(GigErrorAt::CostAmount(key))/>
                            </label>
                        </FinanceField>
                        <FinanceField error=field_error_signal(status, GigErrorAt::Costs)>
                            <label class="field">
                                <span class="field-label">{move || tr!("finance-paid-by")}</span>
                                <select class="select" data-testid="finance-cost-paid-by"
                                    aria-invalid=move || invalid_attr(status.submitted.get() && field_error_is(status, GigErrorAt::Costs))
                                    prop:value=cost.paid_by
                                    on:change=move |event| {
                                        update_cost(costs, key, |row| row.paid_by = event_target_value(&event));
                                        refresh_client_errors.run(());
                                    }>
                                    {people.into_iter().map(|person| view! {
                                        <option value=person.id.to_string()>{person.name}</option>
                                    }).collect_view()}
                                </select>
                            </label>
                        </FinanceField>
                        <button class="wishlist-icon-button is-danger finance-cost-remove" type="button"
                            data-testid="finance-cost-remove"
                            aria-label=move || tr!("finance-remove-cost")
                            title=move || tr!("finance-remove-cost")
                            on:click=move |_| {
                                costs.update(|rows| rows.retain(|row| row.key != key));
                                refresh_client_errors.run(());
                            }>
                            <TrashIcon/>
                        </button>
                    </div>
                }
            }/>
        </div>
    }
}

fn cost_invalid(status: GigFormStatus, at: GigErrorAt) -> bool {
    field_error_is(status, at)
        || (status.submitted.get() && field_error_is(status, GigErrorAt::Costs))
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
