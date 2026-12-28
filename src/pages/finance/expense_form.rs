use super::api::{
    finance_expense_form, finance_private_expense, finance_save_expense,
    finance_save_private_expense,
};
use super::detail::{FinanceField, PRIVATE_HOME, localize_finance_error, strip_server_error};
use super::form::{
    ExpenseErrorAt, FinanceFormActions, FinanceFormChrome, client_expense_errors, expense_error_at,
    field_error_is, field_error_signal, invalid_attr, use_form_alive,
};
use super::money::{input_amount, parse_money, today};
use crate::models::{ExpenseDraft, ExpenseFormData, Member, PrivateExpenseDraft};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use uuid::Uuid;

#[component]
pub fn FinanceExpenseNewPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    view! {
        <super::FinanceGate>
            {move || match member.get().flatten() {
                Some(member) => view! {
                    <ExpenseFormLoader
                        expense_id=None
                        current_member=member
                        test_id="finance-expense-new"
                        title_key="finance-add-expense"
                        back_href="/finance".to_string()
                        back_label_key="finance-back-to-overview"
                    />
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
                    <ExpenseFormLoader
                        expense_id=Some(id)
                        current_member=member
                        test_id="finance-expense-edit"
                        title_key="finance-edit-expense"
                        back_href=format!("/finance/expense/{id}")
                        back_label_key="finance-back"
                    />
                }.into_any(),
                _ => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
fn ExpenseFormLoader(
    expense_id: Option<Uuid>,
    current_member: Member,
    test_id: &'static str,
    title_key: &'static str,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
) -> impl IntoView {
    let data = Resource::new(
        move || expense_id,
        |expense_id| async move { finance_expense_form(expense_id).await },
    );
    let back_href = StoredValue::new(back_href);
    let current_member = StoredValue::new(current_member);
    view! {
        <Suspense fallback=move || view! {
            <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key=back_label_key.unwrap_or("finance-back")>
                <p class="muted">{move || tr!("finance-loading")}</p>
            </FinanceFormChrome>
        }>
            {move || match data.get() {
                Some(Ok(data)) => view! {
                    <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key=back_label_key.unwrap_or("finance-back")>
                        <ExpenseForm data current_member=current_member.get_value()/>
                    </FinanceFormChrome>
                }.into_any(),
                Some(Err(error)) if super::detail::finance_missing(&error) => {
                    view! { <super::FinanceNotFound/> }.into_any()
                }
                Some(Err(error)) => view! {
                    <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key=back_label_key.unwrap_or("finance-back")>
                        <p class="form-error" role="alert">{super::detail::finance_error_message(error)}</p>
                    </FinanceFormChrome>
                }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn ExpenseForm(data: ExpenseFormData, current_member: Member) -> impl IntoView {
    let expense_id = data.expense.as_ref().map(|item| item.id);
    let paid_by = RwSignal::new(
        data.expense
            .as_ref()
            .map(|item| item.paid_by)
            .unwrap_or(current_member.id),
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
        />
    }
}

#[component]
pub(super) fn PrivateExpenseForm(
    expense_id: Option<Uuid>,
    test_id: &'static str,
    title_key: &'static str,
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
    let chrome_back = StoredValue::new(back_href);
    view! {
        <Suspense fallback=move || view! {
            <FinanceFormChrome test_id title_key back_href=chrome_back.get_value() back_label_key=back_label_key.unwrap_or("finance-back")>
                <p class="muted">{move || tr!("finance-loading")}</p>
            </FinanceFormChrome>
        }>
            {move || match data.get() {
                Some(Ok(detail)) => view! {
                    <FinanceFormChrome test_id title_key back_href=chrome_back.get_value() back_label_key=back_label_key.unwrap_or("finance-back")>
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
                        />
                    </FinanceFormChrome>
                }.into_any(),
                Some(Err(error)) if super::detail::finance_missing(&error) => {
                    view! { <super::FinanceNotFound/> }.into_any()
                }
                Some(Err(error)) => view! {
                    <FinanceFormChrome test_id title_key back_href=chrome_back.get_value() back_label_key=back_label_key.unwrap_or("finance-back")>
                        <p class="form-error" role="alert">{super::detail::finance_error_message(error)}</p>
                    </FinanceFormChrome>
                }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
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
) -> impl IntoView {
    let description = RwSignal::new(description);
    let amount = RwSignal::new(amount_cents.map(input_amount).unwrap_or_default());
    let spent_on = RwSignal::new(spent_on.unwrap_or_else(|| today().to_string()));
    let pending = RwSignal::new(false);
    let errors = RwSignal::new(Vec::<(ExpenseErrorAt, String)>::new());
    let server_error = RwSignal::new(None::<(ExpenseErrorAt, String)>);
    let submitted = RwSignal::new(false);
    let description_touched = RwSignal::new(false);
    let date_touched = RwSignal::new(false);
    let amount_touched = RwSignal::new(false);
    let navigate = use_navigate();
    let alive = use_form_alive();
    let description_id = if private {
        "finance-private-description"
    } else {
        "finance-expense-description"
    };
    let date_id = if private {
        "finance-private-date"
    } else {
        "finance-expense-date"
    };
    let amount_id = if private {
        "finance-private-amount"
    } else {
        "finance-expense-amount"
    };
    let save_id = if private {
        "finance-save-private"
    } else {
        "finance-save-expense"
    };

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
            let result = if private {
                finance_save_private_expense(PrivateExpenseDraft {
                    id: expense_id,
                    description: description.get_untracked(),
                    amount_cents,
                    spent_on,
                })
                .await
            } else {
                finance_save_expense(ExpenseDraft {
                    id: expense_id,
                    description: description.get_untracked(),
                    amount_cents,
                    spent_on,
                    paid_by: paid_by.get_untracked(),
                })
                .await
            };
            match result {
                Ok(id) => {
                    let href = if private {
                        format!("/finance/private/{id}")
                    } else {
                        format!("/finance/expense/{id}")
                    };
                    navigate(&href, Default::default());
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
                <FinanceField error=field_error_signal(errors, server_error, submitted, description_touched, ExpenseErrorAt::Description)>
                    <label>
                        <span>{move || tr!("finance-description")}</span>
                        <input class="input finance-edit-title" data-testid=description_id maxlength="80"
                            aria-invalid=move || invalid_attr(field_error_is(errors, server_error, submitted, description_touched, ExpenseErrorAt::Description))
                            prop:value=move || description.get()
                            on:input=move |event| {
                                description.set(event_target_value(&event));
                                mark_touched.run(description_touched);
                            }
                            on:blur=move |_| mark_touched.run(description_touched)/>
                    </label>
                </FinanceField>
                <FinanceField error=field_error_signal(errors, server_error, submitted, date_touched, ExpenseErrorAt::Date)>
                    <label>
                        <span>{move || tr!("finance-date")}</span>
                        <input class="input finance-edit-date" data-testid=date_id type="date"
                            aria-invalid=move || invalid_attr(field_error_is(errors, server_error, submitted, date_touched, ExpenseErrorAt::Date))
                            prop:value=move || spent_on.get()
                            on:input=move |event| {
                                spent_on.set(event_target_value(&event));
                                mark_touched.run(date_touched);
                            }
                            on:blur=move |_| mark_touched.run(date_touched)/>
                    </label>
                </FinanceField>
            </div>
            <section class="card finance-statement">
                <label class="finance-edit-amount">
                    <span>{move || tr!("finance-amount")}</span>
                    <FinanceField error=field_error_signal(errors, server_error, submitted, amount_touched, ExpenseErrorAt::Amount)>
                        <input class="input" data-testid=amount_id inputmode="decimal"
                            aria-invalid=move || invalid_attr(field_error_is(errors, server_error, submitted, amount_touched, ExpenseErrorAt::Amount))
                            prop:value=move || amount.get()
                            on:input=move |event| {
                                amount.set(event_target_value(&event));
                                mark_touched.run(amount_touched);
                            }
                            on:blur=move |_| mark_touched.run(amount_touched)/>
                    </FinanceField>
                </label>
                {(!private).then(|| view! {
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
                })}
            </section>
            <FinanceFormActions
                pending
                cancel_href
                save_test_id=save_id
                error=Signal::derive(move || {
                    server_error.get().and_then(|(at, message)| (at == ExpenseErrorAt::Form).then_some(message))
                })
            />
        </form>
    }
}
