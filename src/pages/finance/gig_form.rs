use super::api::{finance_gig_form, finance_save_gig};
use super::detail::{FinanceBackLink, FinanceField, localize_finance_error, strip_server_error};
use super::money::{input_amount, parse_money, today};
use crate::models::finance_split::{SplitCost, SplitPerson, split_gig};
use crate::models::{
    FinancePerson, GigCostDraft, GigDraft, GigFormData, GigRepaymentDraft, MemberRole, OpenExpense,
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

#[derive(Clone)]
struct CostRow {
    key: usize,
    description: String,
    amount: String,
    paid_by: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum GigErrorAt {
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

type GigFormErrors = Vec<(GigErrorAt, String)>;

#[derive(Clone, Copy)]
struct GigFormStatus {
    errors: RwSignal<GigFormErrors>,
    server_errors: RwSignal<GigFormErrors>,
    submitted: RwSignal<bool>,
    touched: RwSignal<HashSet<GigErrorAt>>,
}

#[component]
pub fn FinanceGigNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <section class="finance-detail finance-gig-detail" data-testid="finance-gig-new">
                <FinanceBackLink href="/finance".to_string()/>
                <GigFormLoader gig_id=None/>
            </section>
        </super::FinanceGate>
    }
}

#[component]
pub fn FinanceGigEditPage() -> impl IntoView {
    let gig_id = super::detail::finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match gig_id.get() {
                Some(id) => view! {
                    <section class="finance-detail finance-gig-detail" data-testid="finance-gig-edit">
                        <FinanceBackLink href=format!("/finance/gig/{id}")/>
                        <GigFormLoader gig_id=Some(id)/>
                    </section>
                }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
pub(super) fn GigFormLoader(gig_id: Option<Uuid>) -> impl IntoView {
    let data = Resource::new(
        move || gig_id,
        |gig_id| async move { finance_gig_form(gig_id).await },
    );
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match data.get() {
                Some(Ok(data)) => view! { <GigForm data/> }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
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
                        paid_by: cost.paid_by.map(|id| id.to_string()).unwrap_or_default(),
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
    let members_share = RwSignal::new(
        data.gig
            .as_ref()
            .is_some_and(|gig| !gig.member_ids.is_empty()),
    );
    let member_ids = members.iter().map(|person| person.id).collect::<Vec<_>>();
    let pending = RwSignal::new(false);
    let status = GigFormStatus {
        errors: RwSignal::new(GigFormErrors::new()),
        server_errors: RwSignal::new(GigFormErrors::new()),
        submitted: RwSignal::new(false),
        touched: RwSignal::new(HashSet::new()),
    };
    let cost_people = data.people.clone();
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
    let alive = Arc::new(AtomicBool::new(true));
    on_cleanup({
        let alive = Arc::clone(&alive);
        move || alive.store(false, Ordering::Relaxed)
    });

    let refresh_client_errors = Callback::new({
        let alive = Arc::clone(&alive);
        move |()| {
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            status.server_errors.set(Vec::new());
            if status.submitted.get_untracked()
                || status.touched.with_untracked(|fields| !fields.is_empty())
            {
                status.errors.set(open_amounts.with_value(|open_amounts| {
                    people.with_value(|people| {
                        partner_ids.with_value(|partner_ids| {
                            client_gig_errors(
                                &name.get_untracked(),
                                &played_on.get_untracked(),
                                &fee.get_untracked(),
                                &costs.get_untracked(),
                                &repayments.get_untracked(),
                                open_amounts,
                                GigShareCheck {
                                    members_share: members_share.get_untracked(),
                                    people,
                                    partner_ids,
                                },
                            )
                        })
                    })
                }));
            }
        }
    });
    let mark_field = Callback::new({
        let alive = Arc::clone(&alive);
        move |at: GigErrorAt| {
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            status.touched.update(|fields| {
                fields.insert(at);
            });
            refresh_client_errors.run(());
        }
    });

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        status.submitted.set(true);
        let client_errors = open_amounts.with_value(|open_amounts| {
            people.with_value(|people| {
                partner_ids.with_value(|partner_ids| {
                    client_gig_errors(
                        &name.get(),
                        &played_on.get(),
                        &fee.get(),
                        &costs.get(),
                        &repayments.get(),
                        open_amounts,
                        GigShareCheck {
                            members_share: members_share.get(),
                            people,
                            partner_ids,
                        },
                    )
                })
            })
        });
        if !client_errors.is_empty() {
            status.errors.set(client_errors);
            status.server_errors.set(Vec::new());
            return;
        }
        let fee_cents = parse_optional_money(&fee.get());
        let Ok(played_on) = played_on.get().parse() else {
            return;
        };
        let cost_drafts = costs
            .get()
            .into_iter()
            .filter_map(|cost| {
                Some(GigCostDraft {
                    description: cost.description,
                    amount_cents: parse_money(&cost.amount)?,
                    paid_by: Uuid::parse_str(&cost.paid_by).ok(),
                })
            })
            .collect::<Vec<_>>();
        let repayment_drafts = repayments
            .get()
            .into_iter()
            .filter(|(_, amount)| !amount.trim().is_empty())
            .filter_map(|(expense_id, amount)| {
                Some(GigRepaymentDraft {
                    expense_id,
                    amount_cents: parse_money(&amount)?,
                })
            })
            .collect::<Vec<_>>();
        pending.set(true);
        status.errors.set(Vec::new());
        status.server_errors.set(Vec::new());
        let navigate = navigate.clone();
        let member_ids = member_ids.clone();
        leptos::task::spawn_local(async move {
            match finance_save_gig(GigDraft {
                id: gig_id,
                name: name.get_untracked(),
                played_on,
                fee_cents,
                member_ids: if members_share.get_untracked() {
                    member_ids
                } else {
                    Vec::new()
                },
                costs: cost_drafts,
                repayments: repayment_drafts,
            })
            .await
            {
                Ok(id) => {
                    navigate(&format!("/finance/gig/{id}"), Default::default());
                    return;
                }
                Err(message) => {
                    let raw = strip_server_error(&message.to_string()).to_string();
                    status
                        .server_errors
                        .set(vec![(gig_error_at(&raw), localize_finance_error(&raw))]);
                }
            }
            pending.set(false);
        });
    };

    let has_members = !members.is_empty();
    let has_open_expenses = !open_expenses.is_empty();

    view! {
        <form class="finance-form" novalidate on:submit=save>
            <div class="finance-detail-header finance-edit-identity">
                <FinanceField error=gig_error_signal(status, GigErrorAt::Name)>
                    <input class="input finance-edit-title" data-testid="finance-gig-name" maxlength="80"
                        aria-label=move || tr!("finance-name")
                        aria-invalid=move || invalid_attr(error_is(status, GigErrorAt::Name))
                        placeholder=move || tr!("finance-name")
                        prop:value=move || name.get()
                        on:input=move |event| {
                            name.set(event_target_value(&event));
                            mark_field.run(GigErrorAt::Name);
                        }
                        on:blur=move |_| mark_field.run(GigErrorAt::Name)/>
                </FinanceField>
                <FinanceField error=gig_error_signal(status, GigErrorAt::Date)>
                    <input class="input finance-edit-date" data-testid="finance-gig-date" type="date"
                        aria-label=move || tr!("finance-date")
                        aria-invalid=move || invalid_attr(error_is(status, GigErrorAt::Date))
                        prop:value=move || played_on.get()
                        on:input=move |event| {
                            played_on.set(event_target_value(&event));
                            mark_field.run(GigErrorAt::Date);
                        }
                        on:blur=move |_| mark_field.run(GigErrorAt::Date)/>
                </FinanceField>
            </div>
            <section class="card finance-statement">
                <label class="finance-edit-amount">
                    <span>{move || tr!("finance-fee")}</span>
                    <FinanceField error=gig_error_signal(status, GigErrorAt::Fee)>
                        <input class="input" data-testid="finance-gig-fee" inputmode="decimal"
                            aria-invalid=move || invalid_attr(error_is(status, GigErrorAt::Fee))
                            prop:value=move || fee.get()
                            on:input=move |event| {
                                fee.set(event_target_value(&event));
                                mark_field.run(GigErrorAt::Fee);
                            }
                            on:blur=move |_| mark_field.run(GigErrorAt::Fee)/>
                    </FinanceField>
                </label>
                <GigCostFields costs next_key people=cost_people status mark_field/>
                <FinanceField error=gig_error_signal(status, GigErrorAt::Costs)/>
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
                            <h2>{move || tr!("finance-claims-gbr")}</h2>
                        </header>
                        <GigRepaymentFields expenses=open_expenses repayments status mark_field/>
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
            <div class="finance-form-actions">
                <FinanceField error=gig_error_signal(status, GigErrorAt::Form)/>
                <button class="btn btn-primary" type="submit" data-testid="finance-save-gig" disabled=move || pending.get()>
                    {move || tr!("finance-save")}
                </button>
            </div>
        </form>
    }
}

fn current_errors(status: GigFormStatus) -> GigFormErrors {
    let client = status.errors.get();
    if client.is_empty() {
        status.server_errors.get()
    } else {
        client
    }
}

fn field_visible(status: GigFormStatus, at: GigErrorAt) -> bool {
    status.submitted.get() || status.touched.with(|fields| fields.contains(&at))
}

fn gig_error_signal(status: GigFormStatus, at: GigErrorAt) -> Signal<Option<String>> {
    Signal::derive(move || {
        field_visible(status, at).then(|| {
            current_errors(status)
                .into_iter()
                .find(|(field, _)| *field == at)
                .map(|(_, message)| message)
        })?
    })
}

fn error_is(status: GigFormStatus, at: GigErrorAt) -> bool {
    field_visible(status, at) && current_errors(status).iter().any(|(field, _)| *field == at)
}

fn invalid_attr(invalid: bool) -> &'static str {
    if invalid { "true" } else { "false" }
}

fn parse_optional_money(value: &str) -> Option<i64> {
    if value.trim().is_empty() {
        None
    } else {
        parse_money(value)
    }
}

fn short_text_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

struct GigShareCheck<'a> {
    members_share: bool,
    people: &'a [FinancePerson],
    partner_ids: &'a [Uuid],
}

fn client_gig_errors(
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
    let mut cost_total = 0_i64;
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
            Some(amount_cents) if amount_cents > 0 => {
                cost_total = cost_total.saturating_add(amount_cents);
            }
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
            partner_pot_cents(fee_cents, cost_total, costs, share)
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

fn partner_pot_cents(
    fee_cents: i64,
    cost_total: i64,
    costs: &[CostRow],
    share: GigShareCheck<'_>,
) -> Option<i64> {
    let partners = split_people(share.people, share.partner_ids);
    let members = if share.members_share {
        share
            .people
            .iter()
            .filter(|person| person.role == MemberRole::Member)
            .map(split_person)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let claims = split_gig(
        fee_cents,
        &partners,
        &members,
        &costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: parse_money(&cost.amount).unwrap_or(0),
                paid_by: Uuid::parse_str(&cost.paid_by).ok(),
            })
            .collect::<Vec<_>>(),
        &[],
    )
    .ok()?;
    let member_take = claims
        .iter()
        .filter(|claim| members.iter().any(|member| member.id == claim.member_id))
        .map(|claim| claim.share_cents)
        .sum::<i64>();
    fee_cents.checked_sub(cost_total)?.checked_sub(member_take)
}

fn split_people(people: &[FinancePerson], ids: &[Uuid]) -> Vec<SplitPerson> {
    ids.iter()
        .filter_map(|id| people.iter().find(|person| person.id == *id))
        .map(split_person)
        .collect()
}

fn split_person(person: &FinancePerson) -> SplitPerson {
    SplitPerson {
        id: person.id,
        name: person.name.clone(),
    }
}

fn gig_error_at(message: &str) -> GigErrorAt {
    match message {
        "Enter a name with 1 to 80 characters" => GigErrorAt::Name,
        "The fee cannot be negative"
        | "The fee is too large"
        | "The fee cannot be removed after payouts are saved" => GigErrorAt::Fee,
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
fn GigMemberShare(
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
fn GigRepaymentFields(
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
fn GigCostFields(
    costs: RwSignal<Vec<CostRow>>,
    next_key: RwSignal<usize>,
    people: Vec<FinancePerson>,
    status: GigFormStatus,
    mark_field: Callback<GigErrorAt>,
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
                                aria-invalid=move || invalid_attr(cost_invalid(status, GigErrorAt::CostAmount(key)))
                                prop:value=cost.amount
                                on:input=move |event| {
                                    update_cost(costs, key, |row| row.amount = event_target_value(&event));
                                    mark_field.run(GigErrorAt::CostAmount(key));
                                }
                                on:blur=move |_| mark_field.run(GigErrorAt::CostAmount(key))/>
                        </FinanceField>
                        <select class="select" data-testid="finance-cost-paid-by"
                            aria-invalid=move || invalid_attr(status.submitted.get() && error_is(status, GigErrorAt::Costs))
                            prop:value=cost.paid_by
                            on:change=move |event| update_cost(costs, key, |row| row.paid_by = event_target_value(&event))>
                            <option value="">{move || tr!("finance-gbr-cash")}</option>
                            {people.into_iter().map(|person| view! {
                                <option value=person.id.to_string()>{person.name}</option>
                            }).collect_view()}
                        </select>
                        <button class="btn btn-ghost btn-sm finance-cost-remove" type="button"
                            data-testid="finance-cost-remove"
                            aria-label=move || tr!("finance-remove-cost")
                            on:click=move |_| costs.update(|rows| rows.retain(|row| row.key != key))>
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
