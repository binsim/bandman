use super::detail::{
    FinanceBackLink, FinanceField, finance_error_message, finance_label, finance_missing,
    localize_finance_error, strip_server_error,
};
use super::money::parse_money;
use crate::models::short_text_ok;
use leptos::prelude::*;
use leptos_fluent::tr;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExpenseErrorAt {
    Description,
    Date,
    Amount,
    PaidBy,
    Form,
}

#[derive(Clone, Copy)]
pub struct FormStatus<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static> {
    pub errors: RwSignal<Vec<(T, String)>>,
    pub server_errors: RwSignal<Vec<(T, String)>>,
    pub submitted: RwSignal<bool>,
    pub touched: RwSignal<HashSet<T>>,
}

impl<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static> FormStatus<T> {
    pub fn new() -> Self {
        Self {
            errors: RwSignal::new(Vec::new()),
            server_errors: RwSignal::new(Vec::new()),
            submitted: RwSignal::new(false),
            touched: RwSignal::new(HashSet::new()),
        }
    }
}

pub fn invalid_attr(invalid: bool) -> &'static str {
    if invalid { "true" } else { "false" }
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
        "Choose who paid this expense" | "The payer cannot change after a repayment" => {
            ExpenseErrorAt::PaidBy
        }
        _ => ExpenseErrorAt::Form,
    }
}

pub fn current_errors<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    status: FormStatus<T>,
) -> Vec<(T, String)> {
    let mut errors = status.errors.get();
    for (field, message) in status.server_errors.get() {
        if !errors.iter().any(|(existing, _)| *existing == field) {
            errors.push((field, message));
        }
    }
    errors
}

pub fn field_visible<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    status: FormStatus<T>,
    at: T,
) -> bool {
    status.submitted.get() || status.touched.with(|fields| fields.contains(&at))
}

pub fn field_error_signal<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    status: FormStatus<T>,
    at: T,
) -> Signal<Option<String>> {
    Signal::derive(move || {
        field_visible(status, at).then(|| {
            current_errors(status)
                .into_iter()
                .find(|(field, _)| *field == at)
                .map(|(_, message)| message)
        })?
    })
}

pub fn field_error_is<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    status: FormStatus<T>,
    at: T,
) -> bool {
    field_visible(status, at) && current_errors(status).iter().any(|(field, _)| *field == at)
}

pub fn mark_field<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    status: FormStatus<T>,
    at: T,
) {
    status.touched.update(|fields| {
        fields.insert(at);
    });
}

pub fn form_error_callbacks<T, F>(
    status: FormStatus<T>,
    alive: Arc<AtomicBool>,
    compute: F,
) -> (Callback<()>, Callback<T>)
where
    T: Copy + Eq + std::hash::Hash + Send + Sync + 'static,
    F: Fn() -> Vec<(T, String)> + Clone + Send + Sync + 'static,
{
    let refresh = Callback::new({
        let alive = Arc::clone(&alive);
        let compute = compute.clone();
        move |()| {
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            status.server_errors.set(Vec::new());
            if status.submitted.get_untracked()
                || status.touched.with_untracked(|fields| !fields.is_empty())
            {
                status.errors.set(compute());
            }
        }
    });
    let mark = Callback::new(move |at: T| {
        if !alive.load(Ordering::Relaxed) {
            return;
        }
        mark_field(status, at);
        refresh.run(());
    });
    (refresh, mark)
}

pub fn spawn_finance_save<T, N, F, Fut>(
    status: FormStatus<T>,
    pending: RwSignal<bool>,
    navigate: N,
    href: impl Fn(Uuid) -> String + 'static,
    error_at: fn(&str) -> T,
    save: F,
) where
    T: Copy + Eq + std::hash::Hash + Send + Sync + 'static,
    N: Fn(&str, leptos_router::NavigateOptions) + Clone + 'static,
    F: FnOnce() -> Fut + 'static,
    Fut: std::future::Future<Output = Result<Uuid, ServerFnError>> + 'static,
{
    pending.set(true);
    status.errors.set(Vec::new());
    status.server_errors.set(Vec::new());
    leptos::task::spawn_local(async move {
        match save().await {
            Ok(id) => navigate(&href(id), Default::default()),
            Err(message) => {
                let raw = strip_server_error(&message.to_string()).to_string();
                status
                    .server_errors
                    .set(vec![(error_at(&raw), localize_finance_error(&raw))]);
                pending.set(false);
            }
        }
    });
}

#[component]
pub fn FinanceFormChrome(
    test_id: &'static str,
    title_key: Option<&'static str>,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
    #[prop(optional)] gig: bool,
    #[prop(optional)] expense: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <section
            class=if gig {
                "finance-detail finance-gig-detail"
            } else if expense {
                "finance-detail finance-expense-detail"
            } else {
                "finance-detail"
            }
            data-testid=test_id
        >
            <FinanceBackLink href=back_href label_key=back_label_key.unwrap_or("finance-back")/>
            {title_key.map(|title_key| view! {
                <h1>{move || finance_label(title_key)}</h1>
            })}
            {children()}
        </section>
    }
}

#[component]
pub fn FinanceFormLoad<T>(
    data: Resource<Result<T, ServerFnError>>,
    test_id: &'static str,
    title_key: Option<&'static str>,
    back_href: String,
    #[prop(optional)] back_label_key: Option<&'static str>,
    #[prop(optional)] gig: bool,
    #[prop(optional)] expense: bool,
    view: Callback<T, AnyView>,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
{
    let back_href = StoredValue::new(back_href);
    let back_label_key = back_label_key.unwrap_or("finance-back");
    view! {
        <Suspense fallback=move || view! {
            <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key gig=gig expense=expense>
                <p class="muted">{move || tr!("finance-loading")}</p>
            </FinanceFormChrome>
        }>
            {move || match data.get() {
                Some(Ok(value)) => view! {
                    <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key gig=gig expense=expense>
                        {view.run(value)}
                    </FinanceFormChrome>
                }.into_any(),
                Some(Err(error)) if finance_missing(&error) => {
                    view! { <super::FinanceNotFound/> }.into_any()
                }
                Some(Err(error)) => view! {
                    <FinanceFormChrome test_id title_key back_href=back_href.get_value() back_label_key gig=gig expense=expense>
                        <p class="form-error" role="alert">{finance_error_message(error)}</p>
                    </FinanceFormChrome>
                }.into_any(),
                None => ().into_any(),
            }}
        </Suspense>
    }
}

#[component]
pub fn FinanceIdPage(view: Callback<Uuid, AnyView>) -> impl IntoView {
    let id = super::detail::finance_route_id();
    view! {
        <super::FinanceGate>
            {move || match id.get() {
                Some(id) => view.run(id),
                None => view! { <super::FinanceNotFound/> }.into_any(),
            }}
        </super::FinanceGate>
    }
}

pub fn finance_resource_view<T: Clone>(
    data: Option<Result<T, ServerFnError>>,
    ok: impl FnOnce(T) -> AnyView,
) -> AnyView {
    match data {
        Some(Ok(value)) => ok(value),
        Some(Err(error)) => super::detail::finance_fetch_view(error),
        None => ().into_any(),
    }
}

#[component]
pub fn FinanceDetailLoad<T>(
    data: Resource<Result<T, ServerFnError>>,
    view: Callback<T, AnyView>,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
{
    view! {
        <Suspense fallback=|| view! { <super::detail::FinanceDetailLoading/> }>
            {move || finance_resource_view(data.get(), |value| view.run(value))}
        </Suspense>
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
