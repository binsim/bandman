use super::api::{finance_private_expense, finance_save_private_expense};
use super::detail::{FinanceBackLink, FinanceField, localize_finance_error, strip_server_error};
use super::money::{input_amount, parse_money, today};
use crate::models::{PrivateExpenseDetail, PrivateExpenseDraft};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

const PRIVATE_HOME: &str = "/finance?tab=private";

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrivateErrorAt {
    Description,
    Date,
    Amount,
    Form,
}

#[component]
pub fn FinancePrivateNewPage() -> impl IntoView {
    view! {
        <super::FinanceGate>
            <section class="finance-detail" data-testid="finance-private-new">
                <FinanceBackLink href=PRIVATE_HOME.to_string()/>
                <PrivateForm expense_id=None/>
            </section>
        </super::FinanceGate>
    }
}

#[component]
pub fn FinancePrivateEditPage() -> impl IntoView {
    let expense_id = super::detail::finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match expense_id.get() {
                Some(id) => view! {
                    <section class="finance-detail" data-testid="finance-private-edit">
                        <FinanceBackLink href=format!("/finance/private/{id}")/>
                        <PrivateFormLoader expense_id=id/>
                    </section>
                }.into_any(),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

#[component]
fn PrivateFormLoader(expense_id: Uuid) -> impl IntoView {
    view! { <PrivateForm expense_id=Some(expense_id)/> }
}

#[component]
fn PrivateForm(expense_id: Option<Uuid>) -> impl IntoView {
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
        <Suspense fallback=|| view! { <p class="muted">{move || tr!("finance-loading")}</p> }>
            {move || match data.get() {
                Some(Ok(detail)) => view! { <PrivateFormFields expense_id detail/> }.into_any(),
                Some(Err(error)) => super::detail::finance_fetch_view(error),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
fn PrivateFormFields(
    expense_id: Option<Uuid>,
    detail: Option<PrivateExpenseDetail>,
) -> impl IntoView {
    let description = RwSignal::new(
        detail
            .as_ref()
            .map(|item| item.description.clone())
            .unwrap_or_default(),
    );
    let amount = RwSignal::new(
        detail
            .as_ref()
            .map(|item| input_amount(item.amount_cents))
            .unwrap_or_default(),
    );
    let spent_on = RwSignal::new(
        detail
            .as_ref()
            .map(|item| item.spent_on.to_string())
            .unwrap_or_else(|| today().to_string()),
    );
    let pending = RwSignal::new(false);
    let errors = RwSignal::new(Vec::<(PrivateErrorAt, String)>::new());
    let server_error = RwSignal::new(None::<(PrivateErrorAt, String)>);
    let submitted = RwSignal::new(false);
    let description_touched = RwSignal::new(false);
    let date_touched = RwSignal::new(false);
    let amount_touched = RwSignal::new(false);
    let navigate = use_navigate();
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
                errors.set(client_private_errors(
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
            client_private_errors(&description.get(), &spent_on.get(), &amount.get());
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
            match finance_save_private_expense(PrivateExpenseDraft {
                id: expense_id,
                description: description.get_untracked(),
                amount_cents,
                spent_on,
            })
            .await
            {
                Ok(id) => {
                    navigate(&format!("/finance/private/{id}"), Default::default());
                    return;
                }
                Err(message) => {
                    let raw = strip_server_error(&message.to_string()).to_string();
                    server_error.set(Some((private_error_at(&raw), localize_finance_error(&raw))));
                }
            }
            pending.set(false);
        });
    };

    view! {
        <form class="finance-form" novalidate on:submit=save>
            <div class="finance-detail-header finance-edit-identity">
                <FinanceField error=private_error_signal(errors, server_error, submitted, description_touched, PrivateErrorAt::Description)>
                    <input class="input finance-edit-title" data-testid="finance-private-description" maxlength="80"
                        aria-label=move || tr!("finance-description")
                        aria-invalid=move || invalid_attr(private_error_is(errors, server_error, submitted, description_touched, PrivateErrorAt::Description))
                        placeholder=move || tr!("finance-description")
                        prop:value=move || description.get()
                        on:input=move |event| {
                            description.set(event_target_value(&event));
                            mark_touched.run(description_touched);
                        }
                        on:blur=move |_| mark_touched.run(description_touched)/>
                </FinanceField>
                <FinanceField error=private_error_signal(errors, server_error, submitted, date_touched, PrivateErrorAt::Date)>
                    <input class="input finance-edit-date" data-testid="finance-private-date" type="date"
                        aria-label=move || tr!("finance-date")
                        aria-invalid=move || invalid_attr(private_error_is(errors, server_error, submitted, date_touched, PrivateErrorAt::Date))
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
                    <FinanceField error=private_error_signal(errors, server_error, submitted, amount_touched, PrivateErrorAt::Amount)>
                        <input class="input" data-testid="finance-private-amount" inputmode="decimal"
                            aria-invalid=move || invalid_attr(private_error_is(errors, server_error, submitted, amount_touched, PrivateErrorAt::Amount))
                            prop:value=move || amount.get()
                            on:input=move |event| {
                                amount.set(event_target_value(&event));
                                mark_touched.run(amount_touched);
                            }
                            on:blur=move |_| mark_touched.run(amount_touched)/>
                    </FinanceField>
                </label>
            </section>
            <div class="finance-form-actions">
                <FinanceField error=Signal::derive(move || {
                    server_error.get().and_then(|(at, message)| (at == PrivateErrorAt::Form).then_some(message))
                })/>
                <button class="btn btn-primary" type="submit" data-testid="finance-save-private" disabled=move || pending.get()>
                    {move || tr!("finance-save")}
                </button>
            </div>
        </form>
    }
}

fn current_private_error(
    errors: RwSignal<Vec<(PrivateErrorAt, String)>>,
    server_error: RwSignal<Option<(PrivateErrorAt, String)>>,
    at: PrivateErrorAt,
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

fn private_error_signal(
    errors: RwSignal<Vec<(PrivateErrorAt, String)>>,
    server_error: RwSignal<Option<(PrivateErrorAt, String)>>,
    submitted: RwSignal<bool>,
    touched: RwSignal<bool>,
    at: PrivateErrorAt,
) -> Signal<Option<String>> {
    Signal::derive(move || {
        (submitted.get() || touched.get())
            .then(|| current_private_error(errors, server_error, at))?
    })
}

fn private_error_is(
    errors: RwSignal<Vec<(PrivateErrorAt, String)>>,
    server_error: RwSignal<Option<(PrivateErrorAt, String)>>,
    submitted: RwSignal<bool>,
    touched: RwSignal<bool>,
    at: PrivateErrorAt,
) -> bool {
    (submitted.get() || touched.get()) && current_private_error(errors, server_error, at).is_some()
}

fn invalid_attr(invalid: bool) -> &'static str {
    if invalid { "true" } else { "false" }
}

fn short_text_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

fn client_private_errors(
    description: &str,
    spent_on: &str,
    amount: &str,
) -> Vec<(PrivateErrorAt, String)> {
    let mut errors = Vec::new();
    if !short_text_ok(description) {
        errors.push((
            PrivateErrorAt::Description,
            tr!("finance-error-description"),
        ));
    }
    if spent_on.parse::<chrono::NaiveDate>().is_err() {
        errors.push((PrivateErrorAt::Date, tr!("finance-invalid-date")));
    }
    match parse_money(amount) {
        Some(amount_cents) if amount_cents > 0 => {}
        Some(_) => errors.push((PrivateErrorAt::Amount, tr!("finance-error-amount-positive"))),
        None => errors.push((PrivateErrorAt::Amount, tr!("finance-invalid-amount"))),
    }
    errors
}

fn private_error_at(message: &str) -> PrivateErrorAt {
    match message {
        "Enter a description with 1 to 80 characters" => PrivateErrorAt::Description,
        "Enter an amount greater than zero" => PrivateErrorAt::Amount,
        _ => PrivateErrorAt::Form,
    }
}
