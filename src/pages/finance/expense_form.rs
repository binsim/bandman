use super::api::{finance_expense_form, finance_save_expense};
use super::money::{input_amount, parse_money, today};
use crate::models::{ExpenseDraft, ExpenseFormData, Member};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseNewPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    view! {
        <super::FinanceGate>
            {move || match member.get().flatten() {
                Some(member) => view! {
                    <section class="finance-detail" data-testid="finance-expense-new">
                        <a class="finance-back" href="/finance" data-testid="finance-back">{move || tr!("finance-back")}</a>
                        <ExpenseFormLoader expense_id=None current_member=member/>
                    </section>
                }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
pub fn FinanceExpenseEditPage() -> impl IntoView {
    let expense_id = super::detail::finance_route_id();
    let member = expect_context::<Resource<Option<Member>>>();
    view! {
        <super::FinanceGate>
            {move || match (expense_id.get(), member.get().flatten()) {
                (Some(id), Some(member)) => view! {
                    <section class="finance-detail" data-testid="finance-expense-edit">
                        <a class="finance-back" href=format!("/finance/expense/{id}") data-testid="finance-back">{move || tr!("finance-back")}</a>
                        <ExpenseFormLoader expense_id=Some(id) current_member=member/>
                    </section>
                }.into_any(),
                _ => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
fn ExpenseFormLoader(expense_id: Option<Uuid>, current_member: Member) -> impl IntoView {
    let data = Resource::new(
        move || expense_id,
        |expense_id| async move { finance_expense_form(expense_id).await },
    );
    view! {
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match data.get() {
                Some(Ok(data)) => view! {
                    <ExpenseForm data current_member=current_member.clone()/>
                }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn ExpenseForm(data: ExpenseFormData, current_member: Member) -> impl IntoView {
    let expense_id = data.expense.as_ref().map(|item| item.id);
    let description = RwSignal::new(
        data.expense
            .as_ref()
            .map(|item| item.description.clone())
            .unwrap_or_default(),
    );
    let amount = RwSignal::new(
        data.expense
            .as_ref()
            .map(|item| input_amount(item.amount_cents))
            .unwrap_or_default(),
    );
    let spent_on = RwSignal::new(
        data.expense
            .as_ref()
            .map(|item| item.spent_on.to_string())
            .unwrap_or_else(|| today().to_string()),
    );
    let paid_by = RwSignal::new(
        data.expense
            .as_ref()
            .map(|item| item.paid_by)
            .unwrap_or(current_member.id),
    );
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let navigate = use_navigate();
    let people = data.people;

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
            <div class="finance-detail-header finance-edit-identity">
                <input class="input finance-edit-title" data-testid="finance-expense-description" maxlength="80" required
                    aria-label=move || tr!("finance-description")
                    placeholder=move || tr!("finance-description")
                    prop:value=move || description.get()
                    on:input=move |event| description.set(event_target_value(&event))/>
                <input class="input finance-edit-date" data-testid="finance-expense-date" type="date" required
                    aria-label=move || tr!("finance-date")
                    prop:value=move || spent_on.get()
                    on:input=move |event| spent_on.set(event_target_value(&event))/>
            </div>
            <section class="card finance-statement">
                <label class="finance-edit-amount">
                    <span>{move || tr!("finance-amount")}</span>
                    <input class="input" data-testid="finance-expense-amount" inputmode="decimal" required
                        prop:value=move || amount.get()
                        on:input=move |event| amount.set(event_target_value(&event))/>
                </label>
                <label class="finance-edit-paid-by">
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
            </section>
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
