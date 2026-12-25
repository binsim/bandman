use super::api::{finance_gig_form, finance_save_gig};
use super::money::{input_amount, parse_money, today};
use crate::models::{
    GigCostDraft, GigDraft, GigFormData, GigRepaymentDraft, MemberRole, OpenExpense,
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[derive(Clone)]
struct CostRow {
    key: usize,
    description: String,
    amount: String,
    paid_by: String,
}

#[component]
pub fn FinanceGigEditPage() -> impl IntoView {
    let gig_id = super::detail::finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match gig_id.get() {
                Some(id) => view! {
                    <section class="finance-detail finance-gig-detail" data-testid="finance-gig-edit">
                        <a class="finance-back" href=format!("/finance/gig/{id}") data-testid="finance-back">{move || tr!("finance-back")}</a>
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
    let error = RwSignal::new(Option::<String>::None);
    let people = data.people.clone();
    let open_expenses = data.open_expenses.clone();
    let editing = gig_id.is_some();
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

    let cost_fields = view! {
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
    };
    let dialog_fields = view! {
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
    };
    let has_members = !members.is_empty();
    let repayment_expenses = open_expenses.clone();

    view! {
        <form class="finance-form" on:submit=save>
            {editing.then(|| view! {
                <div class="finance-detail-header finance-gig-edit-identity">
                    <input class="input finance-gig-edit-name" data-testid="finance-gig-name" maxlength="80" required
                        aria-label=move || tr!("finance-name")
                        prop:value=move || name.get()
                        on:input=move |event| name.set(event_target_value(&event))/>
                    <input class="input finance-gig-edit-date" data-testid="finance-gig-date" type="date" required
                        aria-label=move || tr!("finance-date")
                        prop:value=move || played_on.get()
                        on:input=move |event| played_on.set(event_target_value(&event))/>
                </div>
            })}
            {if editing {
                view! {
                    <section class="card finance-statement">
                        <label class="finance-gig-edit-fee">
                            <span>{move || tr!("finance-fee")}</span>
                            <input class="input" data-testid="finance-gig-fee" inputmode="decimal"
                                prop:value=move || fee.get()
                                on:input=move |event| fee.set(event_target_value(&event))/>
                        </label>
                        {cost_fields}
                    </section>
                }.into_any()
            } else {
                view! {
                    {dialog_fields}
                    {cost_fields}
                }.into_any()
            }}
            {if editing {
                let split_expenses = repayment_expenses.clone();
                let card_expenses = repayment_expenses.clone();
                view! {
                    <div
                        class=move || {
                            if has_members && !split_expenses.is_empty() && !fee.get().trim().is_empty() {
                                "finance-gig-split has-members"
                            } else {
                                "finance-gig-split"
                            }
                        }
                    >
                        {move || {
                            if card_expenses.is_empty() || fee.get().trim().is_empty() {
                                ().into_any()
                            } else {
                                view! {
                                    <section class="card finance-statement">
                                        <header>
                                            <h2>{move || tr!("finance-claims-gbr")}</h2>
                                        </header>
                                        <GigRepaymentFields
                                            expenses=card_expenses.clone()
                                            repayments
                                            show_title=false
                                        />
                                    </section>
                                }.into_any()
                            }
                        }}
                        {has_members.then(|| view! {
                            <section class="card finance-statement finance-gig-members">
                                <header>
                                    <h2>{move || tr!("finance-claims-members")}</h2>
                                </header>
                                <GigMemberShare members_share/>
                            </section>
                        })}
                    </div>
                }.into_any()
            } else {
                view! {
                    {move || {
                        if open_expenses.is_empty() || fee.get().trim().is_empty() {
                            ().into_any()
                        } else {
                            view! {
                                <GigRepaymentFields
                                    expenses=open_expenses.clone()
                                    repayments
                                    show_title=true
                                />
                            }.into_any()
                        }
                    }}
                    {has_members.then(|| view! { <GigMemberShare members_share/> })}
                }.into_any()
            }}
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

#[component]
fn GigMemberShare(members_share: RwSignal<bool>) -> impl IntoView {
    view! {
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
    }
}

#[component]
fn GigRepaymentFields(
    expenses: Vec<OpenExpense>,
    repayments: RwSignal<Vec<(Uuid, String)>>,
    show_title: bool,
) -> impl IntoView {
    view! {
        <div class="finance-repayments" data-testid="finance-repayments">
            {show_title.then(|| view! { <h2>{move || tr!("finance-repayments")}</h2> })}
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
