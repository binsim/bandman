use super::api::{finance_gig_form, finance_save_gig};
use super::detail::FinanceField;
use super::form::{
    FinanceFormActions, FinanceFormLoad, FinanceIdPage, FormStatus, field_error_is,
    field_error_signal, field_visible, form_error_callbacks, invalid_attr, spawn_finance_save,
    use_form_alive,
};
use super::money::{input_amount, parse_money, today};
use crate::components::icons::TrashIcon;
use crate::models::finance_split::{SplitCost, SplitPerson, partner_pot_cents};
use crate::models::{
    FinancePerson, GigCostDraft, GigDraft, GigFormData, GigRepaymentDraft, Member, MemberRole,
    OpenExpense, short_text_ok,
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum GigErrorAt {
    Name,
    Date,
    Fee,
    CostAmount(usize),
    CostDescription(usize),
    Costs,
    Repayment(Uuid),
    Repayments,
    Form,
}

pub(super) type GigFormErrors = Vec<(GigErrorAt, String)>;
pub(super) type GigFormStatus = FormStatus<GigErrorAt>;

#[component]
pub fn FinanceGigNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <GigFormLoader
                gig_id=None
                test_id="finance-gig-new"
                title_key=Some("finance-add-gig")
                back_href="/finance".to_string()
                back_label_key="finance-back-to-overview"
            />
        </super::FinanceGate>
    }
}

#[component]
pub fn FinanceGigEditPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! {
            <GigFormLoader
                gig_id=Some(id)
                test_id="finance-gig-edit"
                title_key=None
                back_href=format!("/finance/gig/{id}")
                back_label_key="finance-back"
            />
        }.into_any())/>
    }
}

#[component]
pub(super) fn GigFormLoader(
    gig_id: Option<Uuid>,
    test_id: &'static str,
    title_key: Option<&'static str>,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
) -> impl IntoView {
    let data = Resource::new(
        move || gig_id,
        |gig_id| async move { finance_gig_form(gig_id).await },
    );
    view! {
        <FinanceFormLoad
            data
            test_id
            title_key
            back_href
            back_label_key=back_label_key.unwrap_or("finance-back")
            gig=true
            view=Callback::new(|data| view! { <GigForm data/> }.into_any())
        />
    }
}

#[component]
fn GigForm(data: GigFormData) -> impl IntoView {
    let gig_id = data.gig.as_ref().map(|gig| gig.id);
    let name = RwSignal::new(
        data.gig
            .as_ref()
            .map(|gig| gig.name.clone())
            .unwrap_or_default(),
    );
    let played_on = RwSignal::new(
        data.gig
            .as_ref()
            .map(|gig| gig.played_on.to_string())
            .unwrap_or_else(|| today().to_string()),
    );
    let fee = RwSignal::new(
        data.gig
            .as_ref()
            .and_then(|gig| gig.fee_cents.map(input_amount))
            .unwrap_or_default(),
    );
    let next_key = RwSignal::new(data.gig.as_ref().map(|gig| gig.costs.len()).unwrap_or(0));
    let costs = RwSignal::new(
        data.gig
            .as_ref()
            .map(|gig| {
                gig.costs
                    .iter()
                    .enumerate()
                    .map(|(index, cost)| CostRow {
                        key: index,
                        description: cost.description.clone(),
                        amount: input_amount(cost.amount_cents),
                        paid_by: cost.paid_by.to_string(),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
    );
    let repayments = RwSignal::new(
        data.open_expenses
            .iter()
            .map(|expense| {
                let amount = data
                    .gig
                    .as_ref()
                    .and_then(|gig| {
                        gig.repayments
                            .iter()
                            .find(|item| item.expense_id == expense.id)
                    })
                    .map(|item| input_amount(item.amount_cents))
                    .unwrap_or_default();
                (expense.id, amount)
            })
            .collect::<Vec<_>>(),
    );
    let members = data
        .people
        .iter()
        .filter(|person| person.role == MemberRole::Member)
        .cloned()
        .collect::<Vec<_>>();
    let snapshot_member_ids = data
        .gig
        .as_ref()
        .map(|gig| gig.member_ids.clone())
        .unwrap_or_default();
    let current_member_ids = members
        .iter()
        .filter(|person| person.active && !data.partner_ids.contains(&person.id))
        .map(|person| person.id)
        .collect::<Vec<_>>();
    let members_share = RwSignal::new(!snapshot_member_ids.is_empty());
    let snapshot_member_ids = StoredValue::new(snapshot_member_ids);
    let current_member_ids = StoredValue::new(current_member_ids);
    let pending = RwSignal::new(false);
    let status = GigFormStatus::new();
    let cost_people = data.people.clone();
    let default_paid_by = expect_context::<Resource<Option<Member>>>()
        .get_untracked()
        .flatten()
        .map(|member| member.id.to_string())
        .or_else(|| data.people.first().map(|person| person.id.to_string()))
        .unwrap_or_default();
    let people = StoredValue::new(data.people);
    let partner_ids = StoredValue::new(data.partner_ids);
    let open_expenses = data.open_expenses;
    let open_amounts = StoredValue::new(
        open_expenses
            .iter()
            .map(|expense| (expense.id, expense.open_cents))
            .collect::<Vec<_>>(),
    );
    let navigate = use_navigate();
    let alive = use_form_alive();

    let inputs = GigFormInputs {
        gig_id,
        name,
        played_on,
        fee,
        costs,
        repayments,
        members_share,
        snapshot_member_ids,
        current_member_ids,
        people,
        partner_ids,
        open_amounts,
    };
    let (refresh_client_errors, mark) =
        form_error_callbacks(status, alive, move || gig_client_errors(inputs));

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        status.submitted.set(true);
        let client_errors = gig_client_errors(inputs);
        if !client_errors.is_empty() {
            status.errors.set(client_errors);
            status.server_errors.set(Vec::new());
            return;
        }
        let Some(draft) = gig_draft(inputs) else {
            return;
        };
        spawn_finance_save(
            status,
            pending,
            navigate.clone(),
            |id| format!("/finance/gig/{id}"),
            gig_error_at,
            move || finance_save_gig(draft),
        );
    };

    let has_members = members.iter().any(|person| person.active)
        || snapshot_member_ids.with_value(|ids| !ids.is_empty());
    let has_open_expenses = !open_expenses.is_empty();

    view! {
        <form class="finance-form" novalidate on:submit=save>
            <fieldset class="finance-form-fields" disabled=move || pending.get()>
            <div class="finance-detail-header finance-edit-identity">
                <FinanceField error=field_error_signal(status, GigErrorAt::Name)>
                    <label class="field">
                        <span class="field-label">{move || tr!("finance-name")}</span>
                        <input class="input finance-edit-title" data-testid="finance-gig-name" maxlength="80"
                            aria-invalid=move || invalid_attr(field_error_is(status, GigErrorAt::Name))
                            prop:value=move || name.get()
                            on:input=move |event| {
                                name.set(event_target_value(&event));
                                mark.run(GigErrorAt::Name);
                            }
                            on:blur=move |_| mark.run(GigErrorAt::Name)/>
                    </label>
                </FinanceField>
                <FinanceField error=field_error_signal(status, GigErrorAt::Date)>
                    <label class="field">
                        <span class="field-label">{move || tr!("finance-date")}</span>
                        <input class="input finance-edit-date" data-testid="finance-gig-date" type="date"
                            aria-invalid=move || invalid_attr(field_error_is(status, GigErrorAt::Date))
                            prop:value=move || played_on.get()
                            on:input=move |event| {
                                played_on.set(event_target_value(&event));
                                mark.run(GigErrorAt::Date);
                            }
                            on:blur=move |_| mark.run(GigErrorAt::Date)/>
                    </label>
                </FinanceField>
            </div>
            <section class="card finance-statement">
                <FinanceField error=field_error_signal(status, GigErrorAt::Fee)>
                    <label class="finance-edit-amount finance-edit-fee">
                        <span class="field-label">{move || tr!("finance-fee")}</span>
                        <input class="input" data-testid="finance-gig-fee" inputmode="decimal"
                            aria-invalid=move || invalid_attr(field_error_is(status, GigErrorAt::Fee))
                            prop:value=move || fee.get()
                            on:input=move |event| {
                                fee.set(event_target_value(&event));
                                mark.run(GigErrorAt::Fee);
                            }
                            on:blur=move |_| mark.run(GigErrorAt::Fee)/>
                    </label>
                </FinanceField>
                <GigCostFields costs next_key people=cost_people default_paid_by status mark refresh_client_errors/>
                <FinanceField error=field_error_signal(status, GigErrorAt::Costs)/>
            </section>
            <div
                class=if has_members && has_open_expenses {
                    "finance-gig-split has-members"
                } else {
                    "finance-gig-split"
                }
            >
                {has_open_expenses.then(|| view! {
                    <section class="card finance-statement">
                        <header>
                            <h2>{move || tr!("finance-repayments")}</h2>
                        </header>
                        <GigRepaymentFields expenses=open_expenses repayments status mark/>
                    </section>
                })}
                {has_members.then(|| view! {
                    <section class="card finance-statement finance-gig-members">
                        <header>
                            <h2>{move || tr!("finance-claims-members")}</h2>
                        </header>
                        <GigMemberShare members_share refresh_client_errors/>
                    </section>
                })}
            </div>
            </fieldset>
            <FinanceFormActions
                pending
                cancel_href=gig_id.map(|id| format!("/finance/gig/{id}")).unwrap_or_else(|| "/finance".to_string())
                save_test_id="finance-save-gig"
                error=field_error_signal(status, GigErrorAt::Form)
            />
        </form>
    }
}

#[derive(Clone, Copy)]
struct GigFormInputs {
    gig_id: Option<Uuid>,
    name: RwSignal<String>,
    played_on: RwSignal<String>,
    fee: RwSignal<String>,
    costs: RwSignal<Vec<CostRow>>,
    repayments: RwSignal<Vec<(Uuid, String)>>,
    members_share: RwSignal<bool>,
    snapshot_member_ids: StoredValue<Vec<Uuid>>,
    current_member_ids: StoredValue<Vec<Uuid>>,
    people: StoredValue<Vec<crate::models::FinancePerson>>,
    partner_ids: StoredValue<Vec<Uuid>>,
    open_amounts: StoredValue<Vec<(Uuid, i64)>>,
}

fn gig_client_errors(inputs: GigFormInputs) -> Vec<(GigErrorAt, String)> {
    inputs.open_amounts.with_value(|open_amounts| {
        inputs.people.with_value(|people| {
            inputs.partner_ids.with_value(|partner_ids| {
                let member_ids = share_member_ids(
                    inputs.members_share.get_untracked(),
                    inputs.snapshot_member_ids,
                    inputs.current_member_ids,
                );
                client_gig_errors(
                    &inputs.name.get_untracked(),
                    &inputs.played_on.get_untracked(),
                    &inputs.fee.get_untracked(),
                    &inputs.costs.get_untracked(),
                    &inputs.repayments.get_untracked(),
                    open_amounts,
                    GigShareCheck {
                        member_ids: &member_ids,
                        people,
                        partner_ids,
                    },
                )
            })
        })
    })
}

fn gig_draft(inputs: GigFormInputs) -> Option<GigDraft> {
    let fee_cents = parse_optional_money(&inputs.fee.get_untracked());
    let played_on = inputs.played_on.get_untracked().parse().ok()?;
    let mut cost_drafts = Vec::new();
    for cost in inputs.costs.get_untracked() {
        cost_drafts.push(GigCostDraft {
            description: cost.description,
            amount_cents: parse_money(&cost.amount)?,
            paid_by: Uuid::parse_str(&cost.paid_by).ok()?,
        });
    }
    let mut repayment_drafts = Vec::new();
    for (expense_id, amount) in inputs.repayments.get_untracked() {
        if amount.trim().is_empty() {
            continue;
        }
        repayment_drafts.push(GigRepaymentDraft {
            expense_id,
            amount_cents: parse_money(&amount)?,
        });
    }
    Some(GigDraft {
        id: inputs.gig_id,
        name: inputs.name.get_untracked(),
        played_on,
        fee_cents,
        member_ids: share_member_ids(
            inputs.members_share.get_untracked(),
            inputs.snapshot_member_ids,
            inputs.current_member_ids,
        ),
        costs: cost_drafts,
        repayments: repayment_drafts,
    })
}

fn parse_optional_money(value: &str) -> Option<i64> {
    if value.trim().is_empty() {
        None
    } else {
        parse_money(value)
    }
}

fn share_member_ids(
    members_share: bool,
    snapshot_member_ids: StoredValue<Vec<Uuid>>,
    current_member_ids: StoredValue<Vec<Uuid>>,
) -> Vec<Uuid> {
    if !members_share {
        Vec::new()
    } else {
        snapshot_member_ids.with_value(|snapshot| {
            if snapshot.is_empty() {
                current_member_ids.get_value()
            } else {
                snapshot.clone()
            }
        })
    }
}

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

pub(super) struct GigShareCheck<'a> {
    pub member_ids: &'a [Uuid],
    pub people: &'a [FinancePerson],
    pub partner_ids: &'a [Uuid],
}

pub(super) fn client_gig_errors(
    name: &str,
    played_on: &str,
    fee: &str,
    costs: &[CostRow],
    repayments: &[(Uuid, String)],
    open_amounts: &[(Uuid, i64)],
    share: GigShareCheck<'_>,
) -> GigFormErrors {
    let mut errors = GigFormErrors::new();
    if !short_text_ok(name) {
        errors.push((GigErrorAt::Name, tr!("finance-error-name")));
    }
    if played_on.parse::<chrono::NaiveDate>().is_err() {
        errors.push((GigErrorAt::Date, tr!("finance-invalid-date")));
    }
    let fee_cents = if fee.trim().is_empty() {
        None
    } else {
        match parse_money(fee) {
            Some(fee_cents) if fee_cents < 0 => {
                errors.push((GigErrorAt::Fee, tr!("finance-error-fee-negative")));
                None
            }
            Some(fee_cents) => Some(fee_cents),
            None => {
                errors.push((GigErrorAt::Fee, tr!("finance-invalid-amount")));
                None
            }
        }
    };
    let mut costs_valid = true;
    for cost in costs {
        if !short_text_ok(&cost.description) {
            errors.push((
                GigErrorAt::CostDescription(cost.key),
                tr!("finance-error-description"),
            ));
            costs_valid = false;
        }
        match parse_money(&cost.amount) {
            Some(amount_cents) if amount_cents > 0 => {}
            Some(_) => {
                errors.push((
                    GigErrorAt::CostAmount(cost.key),
                    tr!("finance-error-cost-positive"),
                ));
                costs_valid = false;
            }
            None => {
                errors.push((
                    GigErrorAt::CostAmount(cost.key),
                    tr!("finance-invalid-amount"),
                ));
                costs_valid = false;
            }
        }
        if Uuid::parse_str(&cost.paid_by).is_err() {
            errors.push((GigErrorAt::Costs, tr!("finance-error-cost-payer")));
            costs_valid = false;
        }
    }
    let mut repayment_total = 0_i64;
    let mut filled_repayments = Vec::new();
    for (expense_id, amount) in repayments {
        if amount.trim().is_empty() {
            continue;
        }
        filled_repayments.push(*expense_id);
        if fee.trim().is_empty() {
            errors.push((
                GigErrorAt::Repayment(*expense_id),
                tr!("finance-repayment-needs-fee"),
            ));
            continue;
        }
        match parse_money(amount) {
            Some(amount_cents) if amount_cents > 0 => {
                if open_amounts
                    .iter()
                    .any(|(id, open_cents)| id == expense_id && amount_cents > *open_cents)
                {
                    errors.push((
                        GigErrorAt::Repayment(*expense_id),
                        tr!("finance-error-repayment-over-open"),
                    ));
                } else {
                    repayment_total = repayment_total.saturating_add(amount_cents);
                }
            }
            Some(_) => errors.push((
                GigErrorAt::Repayment(*expense_id),
                tr!("finance-error-repayment-positive"),
            )),
            None => errors.push((
                GigErrorAt::Repayment(*expense_id),
                tr!("finance-invalid-amount"),
            )),
        }
    }
    if costs_valid
        && repayment_total > 0
        && fee_cents.is_some_and(|fee_cents| {
            form_partner_pot_cents(fee_cents, costs, share)
                .is_some_and(|partner_pot| repayment_total > partner_pot)
        })
    {
        for expense_id in filled_repayments {
            if !errors
                .iter()
                .any(|(field, _)| *field == GigErrorAt::Repayment(expense_id))
            {
                errors.push((
                    GigErrorAt::Repayment(expense_id),
                    tr!("finance-error-repayment-over-fee"),
                ));
            }
        }
    }
    errors
}

pub(super) fn gig_error_at(message: &str) -> GigErrorAt {
    match message {
        "Enter a name with 1 to 80 characters" => GigErrorAt::Name,
        "The fee cannot be negative" | "The fee is too large" => GigErrorAt::Fee,
        "Enter a description with 1 to 80 characters"
        | "Enter a cost greater than zero"
        | "Choose who paid this cost" => GigErrorAt::Costs,
        "Enter the fee before recording repayments"
        | "Enter a repayment greater than zero"
        | "Each expense can be repaid only once per gig"
        | "Repayments cannot be higher than the fee after costs"
        | "Choose an existing expense"
        | "A repayment cannot be higher than the open amount" => GigErrorAt::Repayments,
        _ => GigErrorAt::Form,
    }
}

fn form_partner_pot_cents(
    fee_cents: i64,
    costs: &[CostRow],
    share: GigShareCheck<'_>,
) -> Option<i64> {
    partner_pot_cents(
        fee_cents,
        &split_people(share.people, share.partner_ids),
        &split_people(share.people, share.member_ids),
        &costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: parse_money(&cost.amount).unwrap_or(0),
                paid_by: Uuid::parse_str(&cost.paid_by).unwrap_or(Uuid::nil()),
            })
            .collect::<Vec<_>>(),
    )
    .ok()
}

fn split_people(people: &[FinancePerson], ids: &[Uuid]) -> Vec<SplitPerson> {
    ids.iter()
        .filter_map(|id| people.iter().find(|person| person.id == *id))
        .map(|person| SplitPerson {
            id: person.id,
            name: person.name.clone(),
        })
        .collect()
}
