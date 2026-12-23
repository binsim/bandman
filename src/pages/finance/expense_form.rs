use super::api::{finance_expense, finance_people, finance_save_expense};
use super::money::{input_amount, parse_money, today};
use crate::models::{ExpenseDraft, FinancePerson, Member};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_params_map};
use uuid::Uuid;

#[component]
pub fn FinanceExpenseNewPage() -> impl IntoView {
    view! { <ExpenseFormPage expense_id=None/> }
}

#[component]
pub fn FinanceExpenseEditPage() -> impl IntoView {
    let params = use_params_map();
    let expense_id = Memo::new(move |_| {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    });
    view! {
        {move || match expense_id.get() {
            Some(id) => view! { <ExpenseFormPage expense_id=Some(id)/> }.into_any(),
            None => view! { <p class="form-error">{move || tr!("finance-not-found")}</p> }.into_any(),
        }}
    }
}

#[component]
fn ExpenseFormPage(expense_id: Option<Uuid>) -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let editing = expense_id.is_some();
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match member.get().flatten() {
                Some(member) if member.role.can_access_finance() => view! {
                    <section class="finance-form-page">
                        <a class="finance-back" href="/finance">{move || tr!("finance-back")}</a>
                        <h1>{move || if editing { tr!("finance-edit-expense") } else { tr!("finance-add-expense") }}</h1>
                        <section class="card">
                            <ExpenseFormLoader expense_id current_member=member/>
                        </section>
                    </section>
                }.into_any(),
                _ => view! { <super::FinanceAccessDenied/> }.into_any(),
            }}
        </Suspense>
    }
}

#[component]
pub(super) fn ExpenseFormLoader(expense_id: Option<Uuid>, current_member: Member) -> impl IntoView {
    let data = Resource::new(
        move || expense_id,
        |expense_id| async move {
            let people = finance_people().await?;
            let expense = match expense_id {
                Some(id) => Some(finance_expense(id).await?),
                None => None,
            };
            Ok::<_, ServerFnError>((people, expense))
        },
    );
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match data.get() {
                Some(Ok((people, expense))) => view! {
                    <ExpenseForm people expense current_member=current_member.clone()/>
                }.into_any(),
                Some(Err(error)) => view! { <p class="form-error" role="alert">{error.to_string()}</p> }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn ExpenseForm(
    people: Vec<FinancePerson>,
    expense: Option<crate::models::ExpenseDetail>,
    current_member: Member,
) -> impl IntoView {
    let expense_id = expense.as_ref().map(|item| item.id);
    let description = RwSignal::new(
        expense
            .as_ref()
            .map(|item| item.description.clone())
            .unwrap_or_default(),
    );
    let amount = RwSignal::new(
        expense
            .as_ref()
            .map(|item| input_amount(item.amount_cents))
            .unwrap_or_default(),
    );
    let spent_on = RwSignal::new(
        expense
            .as_ref()
            .map(|item| item.spent_on.to_string())
            .unwrap_or_else(|| today().to_string()),
    );
    let paid_by = RwSignal::new(
        expense
            .as_ref()
            .map(|item| item.paid_by)
            .unwrap_or(current_member.id),
    );
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let navigate = use_navigate();

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let Some(amount_cents) = parse_money(&amount.get()) else {
            error.set(Some(tr!("finance-invalid-amount")));
            return;
        };
        let Ok(spent_on) = spent_on.get().parse() else {
            error.set(Some(tr!("finance-invalid-date")));
            return;
        };
        pending.set(true);
        error.set(None);
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match finance_save_expense(ExpenseDraft {
                id: expense_id,
                description: description.get(),
                amount_cents,
                spent_on,
                paid_by: paid_by.get(),
            })
            .await
            {
                Ok(id) => navigate(&format!("/finance/expense/{id}"), Default::default()),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <form class="finance-form" on:submit=save>
            <label>
                <span>{move || tr!("finance-description")}</span>
                <input class="input" data-testid="finance-expense-description" maxlength="80" required
                    prop:value=move || description.get()
                    on:input=move |event| description.set(event_target_value(&event))/>
            </label>
            <div class="finance-form-grid finance-form-grid-3">
                <label>
                    <span>{move || tr!("finance-amount")}</span>
                    <input class="input" data-testid="finance-expense-amount" inputmode="decimal" required
                        prop:value=move || amount.get()
                        on:input=move |event| amount.set(event_target_value(&event))/>
                </label>
                <label>
                    <span>{move || tr!("finance-date")}</span>
                    <input class="input" data-testid="finance-expense-date" type="date" required
                        prop:value=move || spent_on.get()
                        on:input=move |event| spent_on.set(event_target_value(&event))/>
                </label>
                <label>
                    <span>{move || tr!("finance-paid-by")}</span>
                    <select class="select" data-testid="finance-expense-paid-by"
                        prop:value=move || paid_by.get().to_string()
                        on:change=move |event| {
                            if let Ok(id) = event_target_value(&event).parse() {
                                paid_by.set(id);
                            }
                        }>
                        {people.into_iter().map(|person| view! {
                            <option value=person.id.to_string()>{person.name}</option>
                        }).collect_view()}
                    </select>
                </label>
            </div>
            <div class="finance-form-actions">
                <button class="btn btn-primary" type="submit" data-testid="finance-save-expense" disabled=move || pending.get()>
                    {move || tr!("finance-save")}
                </button>
            </div>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </form>
    }
}
