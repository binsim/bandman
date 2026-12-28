use super::api::{
    finance_expense_form, finance_private_expense, finance_save_expense,
    finance_save_private_expense,
};
use super::detail::{FinanceField, PRIVATE_HOME};
use super::form::{
    ExpenseErrorAt, FinanceFormActions, FinanceFormLoad, FinanceIdPage, FormStatus,
    client_expense_errors, expense_error_at, field_error_is, field_error_signal,
    form_error_callbacks, invalid_attr, spawn_finance_save, use_form_alive,
};
use super::money::{input_amount, parse_money, today};
use super::receipt::{ExpenseReceiptPanel, upload_pending_receipt};
use crate::models::{ExpenseDraft, ExpenseFormData, Member, PrivateExpenseDraft};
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
                test_id="finance-expense-new"
                title_key=Some("finance-add-expense")
                back_href="/finance".to_string()
                back_label_key="finance-back-to-overview"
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
                test_id="finance-expense-edit"
                title_key=None
                back_href=format!("/finance/expense/{id}")
                back_label_key="finance-back"
            />
        }.into_any())/>
    }
}

#[component]
pub fn FinancePrivateNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <PrivateExpenseForm
                expense_id=None
                test_id="finance-private-new"
                title_key=Some("finance-add-expense")
                back_href=PRIVATE_HOME.to_string()
                back_label_key="finance-back-to-private"
            />
        </super::FinanceGate>
    }
}

#[component]
pub fn FinancePrivateEditPage() -> impl IntoView {
    view! {
        <FinanceIdPage view=Callback::new(|id| view! {
            <PrivateExpenseForm
                expense_id=Some(id)
                test_id="finance-private-edit"
                title_key=None
                back_href=format!("/finance/private/{id}")
                back_label_key="finance-back"
            />
        }.into_any())/>
    }
}

#[component]
fn ExpenseFormLoader(
    expense_id: Option<Uuid>,
    test_id: &'static str,
    title_key: Option<&'static str>,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
) -> impl IntoView {
    let data = Resource::new(
        move || expense_id,
        |expense_id| async move { finance_expense_form(expense_id).await },
    );
    view! {
        <FinanceFormLoad
            data
            test_id
            title_key
            back_href
            back_label_key=back_label_key.unwrap_or("finance-back")
            expense=true
            view=Callback::new(move |data| view! {
                <ExpenseForm data/>
            }.into_any())
        />
    }
}

#[component]
fn ExpenseForm(data: ExpenseFormData) -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let expense_id = data.expense.as_ref().map(|item| item.id);
    let paid_by = RwSignal::new(
        data.expense
            .as_ref()
            .map(|item| item.paid_by)
            .or_else(|| member.get_untracked().flatten().map(|member| member.id))
            .unwrap_or_default(),
    );
    let payer_locked = data
        .expense
        .as_ref()
        .is_some_and(|item| item.repaid_cents > 0);
    let people = data.people;
    view! {
        <SharedExpenseForm
            expense_id
            private=false
            description=data.expense.as_ref().map(|item| item.description.clone()).unwrap_or_default()
            amount_cents=data.expense.as_ref().map(|item| item.amount_cents)
            spent_on=data.expense.as_ref().map(|item| item.spent_on.to_string())
            paid_by
            payer_locked
            people
            cancel_href=expense_id.map(|id| format!("/finance/expense/{id}")).unwrap_or_else(|| "/finance".to_string())
            receipt_name=data.expense.as_ref().and_then(|item| item.receipt_name.clone())
        />
    }
}

#[component]
fn PrivateExpenseForm(
    expense_id: Option<Uuid>,
    test_id: &'static str,
    title_key: Option<&'static str>,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
) -> impl IntoView {
    let data = Resource::new(
        move || expense_id,
        |expense_id| async move {
            match expense_id {
                Some(id) => finance_private_expense(id).await.map(Some),
                None => Ok(None),
            }
        },
    );
    view! {
        <FinanceFormLoad
            data
            test_id
            title_key
            back_href
            back_label_key=back_label_key.unwrap_or("finance-back")
            expense=true
            view=Callback::new(move |detail: Option<crate::models::PrivateExpenseDetail>| view! {
                <SharedExpenseForm
                    expense_id
                    private=true
                    description=detail.as_ref().map(|item| item.description.clone()).unwrap_or_default()
                    amount_cents=detail.as_ref().map(|item| item.amount_cents)
                    spent_on=detail.as_ref().map(|item| item.spent_on.to_string())
                    paid_by=RwSignal::new(Uuid::nil())
                    payer_locked=false
                    people=Vec::new()
                    cancel_href=expense_id.map(|id| format!("/finance/private/{id}")).unwrap_or_else(|| PRIVATE_HOME.to_string())
                    receipt_name=detail.as_ref().and_then(|item| item.receipt_name.clone())
                />
            }.into_any())
        />
    }
}

#[component]
fn SharedExpenseForm(
    expense_id: Option<Uuid>,
    private: bool,
    description: String,
    amount_cents: Option<i64>,
    spent_on: Option<String>,
    paid_by: RwSignal<Uuid>,
    payer_locked: bool,
    people: Vec<crate::models::FinancePerson>,
    cancel_href: String,
    receipt_name: Option<String>,
) -> impl IntoView {
    let description = RwSignal::new(description);
    let amount = RwSignal::new(amount_cents.map(input_amount).unwrap_or_default());
    let spent_on = RwSignal::new(spent_on.unwrap_or_else(|| today().to_string()));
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
            move |id| {
                if private {
                    format!("/finance/private/{id}")
                } else {
                    format!("/finance/expense/{id}")
                }
            },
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
                    let _ = upload_pending_receipt(saved, private, receipt_input).await;
                }
                Ok(saved)
            },
        );
    };

    view! {
        <form class="finance-form finance-expense-form" novalidate on:submit=save>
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
