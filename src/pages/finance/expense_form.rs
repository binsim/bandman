use super::api::{finance_expense_form, finance_save_expense};
use super::detail::{FinanceBackLink, FinanceField, localize_finance_error, strip_server_error};
use super::money::{input_amount, parse_money, today};
use crate::models::{ExpenseDraft, ExpenseFormData, Member};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExpenseErrorAt {
    Description,
    Date,
    Amount,
    Form,
}

#[component]
pub fn FinanceExpenseNewPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    view! {
        <super::FinanceGate>
            {move || match member.get().flatten() {
                Some(member) => view! {
                    <section class="finance-detail" data-testid="finance-expense-new">
                        <FinanceBackLink href="/finance".to_string()/>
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
                        <FinanceBackLink href=format!("/finance/expense/{id}")/>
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
    let errors = RwSignal::new(Vec::<(ExpenseErrorAt, String)>::new());
    let server_error = RwSignal::new(None::<(ExpenseErrorAt, String)>);
    let submitted = RwSignal::new(false);
    let description_touched = RwSignal::new(false);
    let date_touched = RwSignal::new(false);
    let amount_touched = RwSignal::new(false);
    let navigate = use_navigate();
    let people = data.people;
    let payer_locked = data
        .expense
        .as_ref()
        .is_some_and(|item| item.repaid_cents > 0);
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
            server_error.set(None);
            if submitted.get_untracked()
                || description_touched.get_untracked()
                || date_touched.get_untracked()
                || amount_touched.get_untracked()
            {
                errors.set(client_expense_errors(
                    &description.get_untracked(),
                    &spent_on.get_untracked(),
                    &amount.get_untracked(),
                ));
            }
        }
    });
    let mark_touched = Callback::new({
        let alive = Arc::clone(&alive);
        move |touched: RwSignal<bool>| {
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            touched.set(true);
            refresh_client_errors.run(());
        }
    });

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        submitted.set(true);
        let client_errors =
            client_expense_errors(&description.get(), &spent_on.get(), &amount.get());
        if !client_errors.is_empty() {
            errors.set(client_errors);
            server_error.set(None);
            return;
        }
        let Some(amount_cents) = parse_money(&amount.get()) else {
            return;
        };
        let Ok(spent_on) = spent_on.get().parse() else {
            return;
        };
        pending.set(true);
        errors.set(Vec::new());
        server_error.set(None);
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match finance_save_expense(ExpenseDraft {
                id: expense_id,
                description: description.get_untracked(),
                amount_cents,
                spent_on,
                paid_by: paid_by.get_untracked(),
            })
            .await
            {
                Ok(id) => {
                    navigate(&format!("/finance/expense/{id}"), Default::default());
                    return;
                }
                Err(message) => {
                    let raw = strip_server_error(&message.to_string()).to_string();
                    server_error.set(Some((expense_error_at(&raw), localize_finance_error(&raw))));
                }
            }
            pending.set(false);
        });
    };

    view! {
        <form class="finance-form" novalidate on:submit=save>
            <div class="finance-detail-header finance-edit-identity">
                <FinanceField error=expense_error_signal(errors, server_error, submitted, description_touched, ExpenseErrorAt::Description)>
                    <input class="input finance-edit-title" data-testid="finance-expense-description" maxlength="80"
                        aria-label=move || tr!("finance-description")
                        aria-invalid=move || invalid_attr(expense_error_is(errors, server_error, submitted, description_touched, ExpenseErrorAt::Description))
                        placeholder=move || tr!("finance-description")
                        prop:value=move || description.get()
                        on:input=move |event| {
                            description.set(event_target_value(&event));
                            mark_touched.run(description_touched);
                        }
                        on:blur=move |_| mark_touched.run(description_touched)/>
                </FinanceField>
                <FinanceField error=expense_error_signal(errors, server_error, submitted, date_touched, ExpenseErrorAt::Date)>
                    <input class="input finance-edit-date" data-testid="finance-expense-date" type="date"
                        aria-label=move || tr!("finance-date")
                        aria-invalid=move || invalid_attr(expense_error_is(errors, server_error, submitted, date_touched, ExpenseErrorAt::Date))
                        prop:value=move || spent_on.get()
                        on:input=move |event| {
                            spent_on.set(event_target_value(&event));
                            mark_touched.run(date_touched);
                        }
                        on:blur=move |_| mark_touched.run(date_touched)/>
                </FinanceField>
            </div>
            <section class="card finance-statement">
                <label class="finance-edit-amount">
                    <span>{move || tr!("finance-amount")}</span>
                    <FinanceField error=expense_error_signal(errors, server_error, submitted, amount_touched, ExpenseErrorAt::Amount)>
                        <input class="input" data-testid="finance-expense-amount" inputmode="decimal"
                            aria-invalid=move || invalid_attr(expense_error_is(errors, server_error, submitted, amount_touched, ExpenseErrorAt::Amount))
                            prop:value=move || amount.get()
                            on:input=move |event| {
                                amount.set(event_target_value(&event));
                                mark_touched.run(amount_touched);
                            }
                            on:blur=move |_| mark_touched.run(amount_touched)/>
                    </FinanceField>
                </label>
                <label class="finance-edit-paid-by">
                    <span>{move || tr!("finance-paid-by")}</span>
                    <select class="select" data-testid="finance-expense-paid-by"
                        prop:value=move || paid_by.get().to_string()
                        disabled=payer_locked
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
                {payer_locked.then(|| view! {
                    <p class="muted" data-testid="finance-payer-locked">{move || tr!("finance-error-payer-locked")}</p>
                })}
            </section>
            <div class="finance-form-actions">
                <FinanceField error=Signal::derive(move || {
                    server_error.get().and_then(|(at, message)| (at == ExpenseErrorAt::Form).then_some(message))
                })/>
                <button class="btn btn-primary" type="submit" data-testid="finance-save-expense" disabled=move || pending.get()>
                    {move || tr!("finance-save")}
                </button>
            </div>
        </form>
    }
}

fn current_expense_error(
    errors: RwSignal<Vec<(ExpenseErrorAt, String)>>,
    server_error: RwSignal<Option<(ExpenseErrorAt, String)>>,
    at: ExpenseErrorAt,
) -> Option<String> {
    errors
        .get()
        .into_iter()
        .find(|(field, _)| *field == at)
        .map(|(_, message)| message)
        .or_else(|| {
            server_error
                .get()
                .and_then(|(field, message)| (field == at).then_some(message))
        })
}

fn expense_error_signal(
    errors: RwSignal<Vec<(ExpenseErrorAt, String)>>,
    server_error: RwSignal<Option<(ExpenseErrorAt, String)>>,
    submitted: RwSignal<bool>,
    touched: RwSignal<bool>,
    at: ExpenseErrorAt,
) -> Signal<Option<String>> {
    Signal::derive(move || {
        (submitted.get() || touched.get())
            .then(|| current_expense_error(errors, server_error, at))?
    })
}

fn expense_error_is(
    errors: RwSignal<Vec<(ExpenseErrorAt, String)>>,
    server_error: RwSignal<Option<(ExpenseErrorAt, String)>>,
    submitted: RwSignal<bool>,
    touched: RwSignal<bool>,
    at: ExpenseErrorAt,
) -> bool {
    (submitted.get() || touched.get()) && current_expense_error(errors, server_error, at).is_some()
}

fn invalid_attr(invalid: bool) -> &'static str {
    if invalid { "true" } else { "false" }
}

fn short_text_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

fn client_expense_errors(
    description: &str,
    spent_on: &str,
    amount: &str,
) -> Vec<(ExpenseErrorAt, String)> {
    let mut errors = Vec::new();
    if !short_text_ok(description) {
        errors.push((
            ExpenseErrorAt::Description,
            tr!("finance-error-description"),
        ));
    }
    if spent_on.parse::<chrono::NaiveDate>().is_err() {
        errors.push((ExpenseErrorAt::Date, tr!("finance-invalid-date")));
    }
    match parse_money(amount) {
        Some(amount_cents) if amount_cents > 0 => {}
        Some(_) => errors.push((ExpenseErrorAt::Amount, tr!("finance-error-amount-positive"))),
        None => errors.push((ExpenseErrorAt::Amount, tr!("finance-invalid-amount"))),
    }
    errors
}

fn expense_error_at(message: &str) -> ExpenseErrorAt {
    match message {
        "Enter a description with 1 to 80 characters" => ExpenseErrorAt::Description,
        "Enter an amount greater than zero"
        | "The amount cannot be lower than the repayments already made" => ExpenseErrorAt::Amount,
        _ => ExpenseErrorAt::Form,
    }
}
