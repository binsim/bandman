use super::detail::{FinanceBackLink, FinanceField, finance_label};
use super::money::parse_money;
use leptos::prelude::*;
use leptos_fluent::tr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExpenseErrorAt {
    Description,
    Date,
    Amount,
    Form,
}

pub fn invalid_attr(invalid: bool) -> &'static str {
    if invalid { "true" } else { "false" }
}

pub fn short_text_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.chars().count() <= 80 && !value.chars().any(char::is_control)
}

pub fn use_form_alive() -> Arc<AtomicBool> {
    let alive = Arc::new(AtomicBool::new(true));
    on_cleanup({
        let alive = Arc::clone(&alive);
        move || alive.store(false, Ordering::Relaxed)
    });
    alive
}

pub fn client_expense_errors(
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

pub fn expense_error_at(message: &str) -> ExpenseErrorAt {
    match message {
        "Enter a description with 1 to 80 characters" => ExpenseErrorAt::Description,
        "Enter an amount greater than zero"
        | "The amount cannot be lower than the repayments already made" => ExpenseErrorAt::Amount,
        _ => ExpenseErrorAt::Form,
    }
}

pub fn current_field_error<T: Copy + PartialEq + Send + Sync + 'static>(
    errors: RwSignal<Vec<(T, String)>>,
    server_error: RwSignal<Option<(T, String)>>,
    at: T,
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

pub fn field_error_signal<T: Copy + PartialEq + Send + Sync + 'static>(
    errors: RwSignal<Vec<(T, String)>>,
    server_error: RwSignal<Option<(T, String)>>,
    submitted: RwSignal<bool>,
    touched: RwSignal<bool>,
    at: T,
) -> Signal<Option<String>> {
    Signal::derive(move || {
        (submitted.get() || touched.get()).then(|| current_field_error(errors, server_error, at))?
    })
}

pub fn field_error_is<T: Copy + PartialEq + Send + Sync + 'static>(
    errors: RwSignal<Vec<(T, String)>>,
    server_error: RwSignal<Option<(T, String)>>,
    submitted: RwSignal<bool>,
    touched: RwSignal<bool>,
    at: T,
) -> bool {
    (submitted.get() || touched.get()) && current_field_error(errors, server_error, at).is_some()
}

#[component]
pub fn FinanceFormChrome(
    test_id: &'static str,
    title_key: &'static str,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
    #[prop(optional)] gig: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <section
            class=if gig { "finance-detail finance-gig-detail" } else { "finance-detail" }
            data-testid=test_id
        >
            <FinanceBackLink href=back_href label_key=back_label_key.unwrap_or("finance-back")/>
            <h1>{move || finance_label(title_key)}</h1>
            {children()}
        </section>
    }
}

#[component]
pub fn FinanceFormActions(
    pending: RwSignal<bool>,
    cancel_href: String,
    save_test_id: &'static str,
    error: Signal<Option<String>>,
) -> impl IntoView {
    view! {
        <div class="form-actions finance-form-actions">
            <Show when=move || error.get().is_some()>
                <FinanceField error/>
            </Show>
            <a class="btn btn-ghost" href=cancel_href data-testid="finance-cancel">
                {move || tr!("admin-cancel")}
            </a>
            <button class="btn btn-primary" type="submit" data-testid=save_test_id disabled=move || pending.get()>
                {move || if pending.get() { tr!("finance-saving") } else { tr!("finance-save") }}
            </button>
        </div>
    }
}
