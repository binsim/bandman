use super::api::{finance_gig_form, finance_save_gig};
use super::detail::FinanceField;
use super::form::{
    FinanceFormActions, FinanceFormLoad, FinanceIdPage, FormStatus, field_error_is,
    field_error_signal, form_error_callbacks, invalid_attr, spawn_finance_save, use_form_alive,
};
use super::gig_form_errors::{GigShareCheck, client_gig_errors, gig_error_at};
use super::gig_form_fields::{CostRow, GigCostFields, GigMemberShare, GigRepaymentFields};
use super::money::{input_amount, parse_money, today};
use crate::models::{GigCostDraft, GigDraft, GigFormData, GigRepaymentDraft, Member, MemberRole};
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
