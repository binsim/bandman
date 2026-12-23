use super::api::{finance_gig_form, finance_save_gig};
use super::money::{input_amount, parse_money, today};
use crate::models::{GigCostDraft, GigDraft, GigFormData, GigRepaymentDraft, Member, MemberRole};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_params_map};
use uuid::Uuid;

#[derive(Clone)]
struct CostRow {
    key: usize,
    id: Option<Uuid>,
    description: String,
    amount: String,
    paid_by: String,
}

#[component]
pub fn FinanceGigNewPage() -> impl IntoView {
    view! { <GigFormPage gig_id=None/> }
}

#[component]
pub fn FinanceGigEditPage() -> impl IntoView {
    let params = use_params_map();
    let gig_id = Memo::new(move |_| {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    });
    view! {
        {move || match gig_id.get() {
            Some(id) => view! { <GigFormPage gig_id=Some(id)/> }.into_any(),
            None => view! { <p class="form-error">{move || tr!("finance-not-found")}</p> }.into_any(),
        }}
    }
}

#[component]
fn GigFormPage(gig_id: Option<Uuid>) -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let editing = gig_id.is_some();
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match member.get().flatten() {
                Some(member) if member.role.can_access_finance() => view! {
                    <section class="finance-form-page">
                        <a class="finance-back" href="/finance">{move || tr!("finance-back")}</a>
                        <h1>{move || if editing { tr!("finance-edit-gig") } else { tr!("finance-add-gig") }}</h1>
                        <section class="card">
                            <GigFormLoader gig_id/>
                        </section>
                    </section>
                }.into_any(),
                _ => view! { <super::FinanceAccessDenied/> }.into_any(),
            }}
        </Suspense>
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
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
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
                        id: Some(cost.id),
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
    let error = RwSignal::new(Option::<String>::None);
    let people = data.people.clone();
    let open_expenses = data.open_expenses.clone();
    let navigate = use_navigate();

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let fee_cents = if fee.get().trim().is_empty() {
            None
        } else {
            let Some(fee_cents) = parse_money(&fee.get()) else {
                error.set(Some(tr!("finance-invalid-amount")));
                return;
            };
            Some(fee_cents)
        };
        let Ok(played_on) = played_on.get().parse() else {
            error.set(Some(tr!("finance-invalid-date")));
            return;
        };
        let mut cost_drafts = Vec::new();
        for cost in costs.get() {
            let Some(amount_cents) = parse_money(&cost.amount) else {
                error.set(Some(tr!("finance-invalid-amount")));
                return;
            };
            cost_drafts.push(GigCostDraft {
                id: cost.id,
                description: cost.description,
                amount_cents,
                paid_by: Uuid::parse_str(&cost.paid_by).ok(),
            });
        }
        let mut repayment_drafts = Vec::new();
        for (expense_id, amount) in repayments.get() {
            if fee_cents.is_none() || amount.trim().is_empty() {
                continue;
            }
            let Some(amount_cents) = parse_money(&amount) else {
                error.set(Some(tr!("finance-invalid-amount")));
                return;
            };
            repayment_drafts.push(GigRepaymentDraft {
                expense_id,
                amount_cents,
            });
        }
        pending.set(true);
        error.set(None);
        let navigate = navigate.clone();
        let member_ids = member_ids.clone();
        leptos::task::spawn_local(async move {
            match finance_save_gig(GigDraft {
                id: gig_id,
                name: name.get(),
                played_on,
                fee_cents,
                member_ids: if members_share.get() {
                    member_ids
                } else {
                    Vec::new()
                },
                costs: cost_drafts,
                repayments: repayment_drafts,
            })
            .await
            {
                Ok(id) => navigate(&format!("/finance/gig/{id}"), Default::default()),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <form class="finance-form" on:submit=save>
            <label>
                <span>{move || tr!("finance-name")}</span>
                <input class="input" data-testid="finance-gig-name" maxlength="80" required
                    prop:value=move || name.get()
                    on:input=move |event| name.set(event_target_value(&event))/>
            </label>
            <div class="finance-form-grid finance-form-grid-2">
                <label>
                    <span>{move || tr!("finance-date")}</span>
                    <input class="input" data-testid="finance-gig-date" type="date" required
                        prop:value=move || played_on.get()
                        on:input=move |event| played_on.set(event_target_value(&event))/>
                </label>
                <label>
                    <span>{move || tr!("finance-fee")}</span>
                    <input class="input" data-testid="finance-gig-fee" inputmode="decimal"
                        prop:value=move || fee.get()
                        on:input=move |event| fee.set(event_target_value(&event))/>
                    <span class="muted">{move || tr!("finance-fee-optional")}</span>
                </label>
            </div>
            <div class="finance-costs">
                <div class="finance-section-head">
                    <h2>{move || tr!("finance-costs")}</h2>
                    <button class="btn btn-ghost btn-sm" type="button" data-testid="finance-add-cost"
                        on:click=move |_| {
                            let key = next_key.get();
                            next_key.set(key + 1);
                            costs.update(|rows| rows.push(CostRow {
                                key,
                                id: None,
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
                            <input class="input" data-testid="finance-cost-description" placeholder=move || tr!("finance-description")
                                prop:value=cost.description
                                on:input=move |event| update_cost(costs, key, |row| row.description = event_target_value(&event))/>
                            <input class="input" data-testid="finance-cost-amount" inputmode="decimal" placeholder=move || tr!("finance-amount")
                                prop:value=cost.amount
                                on:input=move |event| update_cost(costs, key, |row| row.amount = event_target_value(&event))/>
                            <select class="select"
                                prop:value=cost.paid_by
                                on:change=move |event| update_cost(costs, key, |row| row.paid_by = event_target_value(&event))>
                                <option value="">{move || tr!("finance-gbr-cash")}</option>
                                {people.into_iter().map(|person| view! {
                                    <option value=person.id.to_string()>{person.name}</option>
                                }).collect_view()}
                            </select>
                            <button class="btn btn-ghost btn-sm finance-cost-remove" type="button"
                                aria-label=move || tr!("finance-remove-cost")
                                on:click=move |_| costs.update(|rows| rows.retain(|row| row.key != key))>
                                "×"
                            </button>
                        </div>
                    }
                }/>
            </div>
            {move || {
                if open_expenses.is_empty() || fee.get().trim().is_empty() {
                    ().into_any()
                } else {
                    let expenses = open_expenses.clone();
                    view! {
                        <div class="finance-repayments" data-testid="finance-repayments">
                            <h2>{move || tr!("finance-repayments")}</h2>
                            {expenses.into_iter().map(|expense| {
                                let expense_id = expense.id;
                                view! {
                                    <label class="finance-repayment-row">
                                        <span>
                                            <strong>{expense.description}</strong>
                                            <span class="muted">{expense.paid_by_name} " · " {tr!("finance-open-amount", {"amount" => super::money::money(expense.open_cents)})}</span>
                                        </span>
                                        <input class="input" inputmode="decimal" data-testid="finance-repayment-amount"
                                            placeholder=move || tr!("finance-amount")
                                            prop:value=move || repayment_amount(repayments, expense_id)
                                            on:input=move |event| set_repayment(repayments, expense_id, event_target_value(&event))/>
                                    </label>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}
            {(!members.is_empty()).then(|| view! {
                <label class="finance-share-option" data-testid="finance-member-shares">
                    <input
                        type="checkbox"
                        data-testid="finance-members-share"
                        prop:checked=move || members_share.get()
                        on:change=move |event| members_share.set(event_target_checked(&event))
                    />
                    <span>
                        <strong>{move || tr!("finance-member-shares")}</strong>
                        <span class="muted">{move || tr!("finance-member-shares-hint")}</span>
                    </span>
                </label>
            })}
            <div class="finance-form-actions">
                <button class="btn btn-primary" type="submit" data-testid="finance-save-gig" disabled=move || pending.get()>
                    {move || tr!("finance-save")}
                </button>
            </div>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </form>
    }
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
