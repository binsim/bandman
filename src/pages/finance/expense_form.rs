use super::api::{
    finance_expense_form, finance_private_expense, finance_save_expense,
    finance_save_private_expense,
};
use super::detail::{EXPENSE_SHELL, FinanceField, PRIVATE_HOME};
use super::form::{
    FinanceFormActions, FinanceFormLoad, FinanceIdPage, FormStatus, field_error_is,
    field_error_signal, form_error_callbacks, invalid_attr, spawn_finance_save, use_form_alive,
};
use super::money::{input_amount, parse_money, today};
use super::receipt::{ExpenseReceiptPanel, upload_receipt};
use crate::models::{ExpenseDraft, FinancePerson, Member, PrivateExpenseDraft};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <ExpenseFormLoader
                expense_id=None
                private=false
                test_id="finance-expense-new"
                title_key=Some("finance-add-expense")
            />
        </super::FinanceGate>
    }
}

#[component]
pub fn FinanceExpenseEditPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! {
            <ExpenseFormLoader
                expense_id=Some(id)
                private=false
                test_id="finance-expense-edit"
                title_key=None
            />
        }.into_any())/>
    }
}

#[component]
pub fn FinancePrivateNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <ExpenseFormLoader
                expense_id=None
                private=true
                test_id="finance-private-new"
                title_key=Some("finance-add-expense")
            />
        </super::FinanceGate>
    }
}

#[component]
pub fn FinancePrivateEditPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! {
            <ExpenseFormLoader
                expense_id=Some(id)
                private=true
                test_id="finance-private-edit"
                title_key=None
            />
        }.into_any())/>
    }
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
struct ExpenseFormSeed {
    description: String,
    amount_cents: Option<i64>,
    spent_on: Option<String>,
    paid_by: Option<Uuid>,
    payer_locked: bool,
    people: Vec<FinancePerson>,
    receipt_name: Option<String>,
}

#[component]
fn ExpenseFormLoader(
    expense_id: Option<Uuid>,
    private: bool,
    test_id: &'static str,
    title_key: Option<&'static str>,
) -> impl IntoView {
    let data = Resource::new(
        move || (expense_id, private),
        |(expense_id, private)| async move { load_expense_form(expense_id, private).await },
    );
    let back_href = expense_form_href(expense_id, private);
    let back_label_key = match expense_id {
        Some(_) => "finance-back",
        None if private => "finance-back-to-private",
        None => "finance-back-to-overview",
    };
    view! {
        <FinanceFormLoad
            data
            test_id
            title_key
            back_href=back_href.clone()
            back_label_key
            shell_class=EXPENSE_SHELL
            view=Callback::new(move |seed: ExpenseFormSeed| view! {
                <SharedExpenseForm expense_id private seed cancel_href=back_href.clone()/>
            }.into_any())
        />
    }
}

async fn load_expense_form(
    expense_id: Option<Uuid>,
    private: bool,
) -> Result<ExpenseFormSeed, ServerFnError> {
    let mut seed = ExpenseFormSeed {
        description: String::new(),
        amount_cents: None,
        spent_on: None,
        paid_by: None,
        payer_locked: false,
        people: Vec::new(),
        receipt_name: None,
    };
    if private {
        if let Some(id) = expense_id {
            let detail = finance_private_expense(id).await?;
            seed.description = detail.description;
            seed.amount_cents = Some(detail.amount_cents);
            seed.spent_on = Some(detail.spent_on.to_string());
            seed.receipt_name = detail.receipt_name;
        }
    } else {
        let data = finance_expense_form(expense_id).await?;
        seed.people = data.people;
        if let Some(expense) = data.expense {
            seed.description = expense.description;
            seed.amount_cents = Some(expense.amount_cents);
            seed.spent_on = Some(expense.spent_on.to_string());
            seed.paid_by = Some(expense.paid_by);
            seed.payer_locked = expense.repaid_cents > 0;
            seed.receipt_name = expense.receipt_name;
        }
    }
    Ok(seed)
}

fn expense_form_href(expense_id: Option<Uuid>, private: bool) -> String {
    match (expense_id, private) {
        (Some(id), true) => format!("/finance/private/{id}"),
        (Some(id), false) => format!("/finance/expense/{id}"),
        (None, true) => PRIVATE_HOME.to_string(),
        (None, false) => "/finance".to_string(),
    }
}

#[component]
fn SharedExpenseForm(
    expense_id: Option<Uuid>,
    private: bool,
    seed: ExpenseFormSeed,
    cancel_href: String,
) -> impl IntoView {
    let description = RwSignal::new(seed.description);
    let amount = RwSignal::new(seed.amount_cents.map(input_amount).unwrap_or_default());
    let spent_on = RwSignal::new(seed.spent_on.unwrap_or_else(|| today().to_string()));
    let paid_by = RwSignal::new(seed.paid_by.unwrap_or_else(|| {
        expect_context::<Resource<Option<Member>>>()
            .get_untracked()
            .flatten()
            .map(|member| member.id)
            .unwrap_or_default()
    }));
    let payer_locked = seed.payer_locked;
    let people = seed.people;
    let receipt_name = seed.receipt_name;
    let pending = RwSignal::new(false);
    let status = FormStatus::<ExpenseErrorAt>::new();
    let navigate = use_navigate();
    let alive = use_form_alive();
    let receipt_input = NodeRef::<leptos::html::Input>::new();

    let (_, mark) = form_error_callbacks(status, alive, move || {
        client_expense_errors(
            &description.get_untracked(),
            &spent_on.get_untracked(),
            &amount.get_untracked(),
        )
    });

    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        status.submitted.set(true);
        let client_errors =
            client_expense_errors(&description.get(), &spent_on.get(), &amount.get());
        if !client_errors.is_empty() {
            status.errors.set(client_errors);
            status.server_errors.set(Vec::new());
            return;
        }
        let Some(amount_cents) = parse_money(&amount.get()) else {
            return;
        };
        let Ok(spent_on_value) = spent_on.get().parse() else {
            return;
        };
        let description_value = description.get();
        let paid_by_value = paid_by.get();
        spawn_finance_save(
            status,
            pending,
            navigate.clone(),
            move |id| expense_form_href(Some(id), private),
            expense_error_at,
            move || async move {
                let saved = if private {
                    finance_save_private_expense(PrivateExpenseDraft {
                        id: expense_id,
                        description: description_value,
                        amount_cents,
                        spent_on: spent_on_value,
                    })
                    .await
                } else {
                    finance_save_expense(ExpenseDraft {
                        id: expense_id,
                        description: description_value,
                        amount_cents,
                        spent_on: spent_on_value,
                        paid_by: paid_by_value,
                    })
                    .await
                }?;
                if expense_id.is_none() {
                    let _ = upload_receipt(saved, private, receipt_input).await;
                }
                Ok(saved)
            },
        );
    };

    view! {
        <form class="finance-form" novalidate on:submit=save>
            <fieldset class="finance-form-fields" disabled=move || pending.get()>
            <div class="finance-detail-header finance-edit-identity">
                <FinanceField error=field_error_signal(status, ExpenseErrorAt::Description)>
                    <label class="field">
                        <span class="field-label">{move || tr!("finance-description")}</span>
                        <input class="input finance-edit-title" data-testid="finance-expense-description" maxlength="80"
                            aria-invalid=move || invalid_attr(field_error_is(status, ExpenseErrorAt::Description))
                            prop:value=move || description.get()
                            on:input=move |event| {
                                description.set(event_target_value(&event));
                                mark.run(ExpenseErrorAt::Description);
                            }
                            on:blur=move |_| mark.run(ExpenseErrorAt::Description)/>
                    </label>
                </FinanceField>
                <FinanceField error=field_error_signal(status, ExpenseErrorAt::Date)>
                    <label class="field">
                        <span class="field-label">{move || tr!("finance-date")}</span>
                        <input class="input finance-edit-date" data-testid="finance-expense-date" type="date"
                            aria-invalid=move || invalid_attr(field_error_is(status, ExpenseErrorAt::Date))
                            prop:value=move || spent_on.get()
                            on:input=move |event| {
                                spent_on.set(event_target_value(&event));
                                mark.run(ExpenseErrorAt::Date);
                            }
                            on:blur=move |_| mark.run(ExpenseErrorAt::Date)/>
                    </label>
                </FinanceField>
            </div>
            </fieldset>
            <div class="wishlist-issue-layout finance-expense-layout">
            <div class="wishlist-issue-main finance-expense-main">
            <fieldset class="finance-form-fields" disabled=move || pending.get()>
            <section class="card finance-statement">
                <FinanceField error=field_error_signal(status, ExpenseErrorAt::Amount)>
                    <label class="field finance-edit-amount">
                        <span class="field-label">{move || tr!("finance-amount")}</span>
                        <input class="input" data-testid="finance-expense-amount" inputmode="decimal"
                            aria-invalid=move || invalid_attr(field_error_is(status, ExpenseErrorAt::Amount))
                            prop:value=move || amount.get()
                            on:input=move |event| {
                                amount.set(event_target_value(&event));
                                mark.run(ExpenseErrorAt::Amount);
                            }
                            on:blur=move |_| mark.run(ExpenseErrorAt::Amount)/>
                    </label>
                </FinanceField>
                {(!private).then(|| view! {
                    <FinanceField error=field_error_signal(status, ExpenseErrorAt::PaidBy)>
                        <label class="field finance-edit-paid-by">
                            <span class="field-label">{move || tr!("finance-paid-by")}</span>
                            <select class="select" data-testid="finance-expense-paid-by"
                                aria-invalid=move || invalid_attr(field_error_is(status, ExpenseErrorAt::PaidBy))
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
                    </FinanceField>
                    {payer_locked.then(|| view! {
                        <p class="muted" data-testid="finance-payer-locked">{move || tr!("finance-error-payer-locked")}</p>
                    })}
                })}
            </section>
            </fieldset>
            <FinanceFormActions
                pending
                cancel_href
                save_test_id="finance-save-expense"
                error=field_error_signal(status, ExpenseErrorAt::Form)
            />
            </div>
            <aside class="wishlist-issue-sidebar finance-expense-sidebar">
                <ExpenseReceiptPanel
                    expense_id
                    initial_name=receipt_name
                    private
                    input_ref=receipt_input
                />
            </aside>
            </div>
        </form>
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ExpenseErrorAt {
    Description,
    Date,
    Amount,
    PaidBy,
    Form,
}

fn client_expense_errors(
    description: &str,
    spent_on: &str,
    amount: &str,
) -> Vec<(ExpenseErrorAt, String)> {
    let mut errors = Vec::new();
    if !crate::models::short_text_ok(description) {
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
        "Choose who paid this expense" | "The payer cannot change after a repayment" => {
            ExpenseErrorAt::PaidBy
        }
        _ => ExpenseErrorAt::Form,
    }
}
