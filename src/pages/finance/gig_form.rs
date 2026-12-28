use super::api::{finance_gig_form, finance_save_gig};
use super::detail::{FinanceField, localize_finance_error, strip_server_error};
use super::form::{FinanceFormActions, FinanceFormChrome, invalid_attr, use_form_alive};
use super::gig_form_errors::{GigShareCheck, client_gig_errors, gig_error_at};
use super::gig_form_fields::{CostRow, GigCostFields, GigMemberShare, GigRepaymentFields};
use super::money::{input_amount, parse_money, today};
use crate::models::{GigCostDraft, GigDraft, GigFormData, GigRepaymentDraft, MemberRole};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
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

#[derive(Clone, Copy)]
pub(super) struct GigFormStatus {
    pub errors: RwSignal<GigFormErrors>,
    pub server_errors: RwSignal<GigFormErrors>,
    pub submitted: RwSignal<bool>,
    pub touched: RwSignal<HashSet<GigErrorAt>>,
}

#[component]
pub fn FinanceGigNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <GigFormLoader
                gig_id=None
                test_id="finance-gig-new"
                title_key="finance-add-gig"
                back_href="/finance".to_string()
                back_label_key="finance-back-to-overview"
            />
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
                    <GigFormLoader
                        gig_id=Some(id)
                        test_id="finance-gig-edit"
                        title_key="finance-edit-gig"
                        back_href=format!("/finance/gig/{id}")
                        back_label_key="finance-back"
                    />
                }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
pub(super) fn GigFormLoader(
    gig_id: Option<Uuid>,
    test_id: &'static str,
    title_key: &'static str,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
) -> impl IntoView {
    let data = Resource::new(
        move || gig_id,
        |gig_id| async move { finance_gig_form(gig_id).await },
    );
    let back_href = StoredValue::new(back_href);
    view! {
        <Suspense fallback=move || view! {
            <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key=back_label_key.unwrap_or("finance-back") gig=true>
                <p class="muted">{move || tr!("finance-loading")}</p>
            </FinanceFormChrome>
        }>
            {move || match data.get() {
                Some(Ok(data)) => view! {
                    <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key=back_label_key.unwrap_or("finance-back") gig=true>
                        <GigForm data/>
                    </FinanceFormChrome>
                }.into_any(),
                Some(Err(error)) if super::detail::finance_missing(&error) => {
                    view! { <super::FinanceNotFound/> }.into_any()
                }
                Some(Err(error)) => view! {
                    <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key=back_label_key.unwrap_or("finance-back") gig=true>
                        <p class="form-error" role="alert">{super::detail::finance_error_message(error)}</p>
                    </FinanceFormChrome>
                }.into_any(),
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
    let alive = use_form_alive();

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
                            let member_ids = share_member_ids(
                                members_share.get_untracked(),
                                snapshot_member_ids,
                                current_member_ids,
                            );
                            client_gig_errors(
                                &name.get_untracked(),
                                &played_on.get_untracked(),
                                &fee.get_untracked(),
                                &costs.get_untracked(),
                                &repayments.get_untracked(),
                                open_amounts,
                                GigShareCheck {
                                    member_ids: &member_ids,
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
                    let member_ids = share_member_ids(
                        members_share.get(),
                        snapshot_member_ids,
                        current_member_ids,
                    );
                    client_gig_errors(
                        &name.get(),
                        &played_on.get(),
                        &fee.get(),
                        &costs.get(),
                        &repayments.get(),
                        open_amounts,
                        GigShareCheck {
                            member_ids: &member_ids,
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
        let mut cost_drafts = Vec::new();
        for cost in costs.get() {
            let Some(amount_cents) = parse_money(&cost.amount) else {
                return;
            };
            cost_drafts.push(GigCostDraft {
                description: cost.description,
                amount_cents,
                paid_by: Uuid::parse_str(&cost.paid_by).ok(),
            });
        }
        let mut repayment_drafts = Vec::new();
        for (expense_id, amount) in repayments.get() {
            if amount.trim().is_empty() {
                continue;
            }
            let Some(amount_cents) = parse_money(&amount) else {
                return;
            };
            repayment_drafts.push(GigRepaymentDraft {
                expense_id,
                amount_cents,
            });
        }
        pending.set(true);
        status.errors.set(Vec::new());
        status.server_errors.set(Vec::new());
        let navigate = navigate.clone();
        let member_ids = share_member_ids(
            members_share.get_untracked(),
            snapshot_member_ids,
            current_member_ids,
        );
        leptos::task::spawn_local(async move {
            match finance_save_gig(GigDraft {
                id: gig_id,
                name: name.get_untracked(),
                played_on,
                fee_cents,
                member_ids,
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

    let has_members = members.iter().any(|person| person.active)
        || snapshot_member_ids.with_value(|ids| !ids.is_empty());
    let has_open_expenses = !open_expenses.is_empty();

    view! {
        <form class="finance-form" novalidate on:submit=save>
            <div class="finance-detail-header finance-edit-identity">
                <FinanceField error=gig_error_signal(status, GigErrorAt::Name)>
                    <label>
                        <span>{move || tr!("finance-name")}</span>
                        <input class="input finance-edit-title" data-testid="finance-gig-name" maxlength="80"
                            aria-invalid=move || invalid_attr(error_is(status, GigErrorAt::Name))
                            prop:value=move || name.get()
                            on:input=move |event| {
                                name.set(event_target_value(&event));
                                mark_field.run(GigErrorAt::Name);
                            }
                            on:blur=move |_| mark_field.run(GigErrorAt::Name)/>
                    </label>
                </FinanceField>
                <FinanceField error=gig_error_signal(status, GigErrorAt::Date)>
                    <label>
                        <span>{move || tr!("finance-date")}</span>
                        <input class="input finance-edit-date" data-testid="finance-gig-date" type="date"
                            aria-invalid=move || invalid_attr(error_is(status, GigErrorAt::Date))
                            prop:value=move || played_on.get()
                            on:input=move |event| {
                                played_on.set(event_target_value(&event));
                                mark_field.run(GigErrorAt::Date);
                            }
                            on:blur=move |_| mark_field.run(GigErrorAt::Date)/>
                    </label>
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
                <GigCostFields costs next_key people=cost_people status mark_field refresh_client_errors/>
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
                            <h2>{move || tr!("finance-repayments")}</h2>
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
            <FinanceFormActions
                pending
                cancel_href=gig_id.map(|id| format!("/finance/gig/{id}")).unwrap_or_else(|| "/finance".to_string())
                save_test_id="finance-save-gig"
                error=gig_error_signal(status, GigErrorAt::Form)
            />
        </form>
    }
}

pub(super) fn current_errors(status: GigFormStatus) -> GigFormErrors {
    let client = status.errors.get();
    if client.is_empty() {
        status.server_errors.get()
    } else {
        client
    }
}

pub(super) fn field_visible(status: GigFormStatus, at: GigErrorAt) -> bool {
    status.submitted.get() || status.touched.with(|fields| fields.contains(&at))
}

pub(super) fn gig_error_signal(status: GigFormStatus, at: GigErrorAt) -> Signal<Option<String>> {
    Signal::derive(move || {
        field_visible(status, at).then(|| {
            current_errors(status)
                .into_iter()
                .find(|(field, _)| *field == at)
                .map(|(_, message)| message)
        })?
    })
}

pub(super) fn error_is(status: GigFormStatus, at: GigErrorAt) -> bool {
    field_visible(status, at) && current_errors(status).iter().any(|(field, _)| *field == at)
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
