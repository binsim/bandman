use super::money::format_date;
use crate::components::icons::{EditIcon, TrashIcon};
use chrono::NaiveDate;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

fn gig_status_label(key: &str) -> String {
    match key {
        "finance-fee-missing" => tr!("finance-fee-missing"),
        "finance-unpaid" => tr!("finance-unpaid"),
        _ => tr!("finance-payout-settled"),
    }
}

pub fn finance_label(key: &str) -> String {
    match key {
        "finance-back-to-overview" => tr!("finance-back-to-overview"),
        "finance-back-to-private" => tr!("finance-back-to-private"),
        "finance-delete-gig-title" => tr!("finance-delete-gig-title"),
        "finance-delete-expense-title" => tr!("finance-delete-expense-title"),
        "finance-gigs" => tr!("finance-gigs"),
        "finance-expenses" => tr!("finance-expenses"),
        "finance-add-gig" => tr!("finance-add-gig"),
        "finance-add-expense" => tr!("finance-add-expense"),
        "finance-add-private" => tr!("finance-add-private"),
        "finance-edit-gig" => tr!("finance-edit-gig"),
        "finance-edit-expense" => tr!("finance-edit-expense"),
        "finance-edit-private" => tr!("finance-edit-private"),
        "finance-empty-gigs" => tr!("finance-empty-gigs"),
        "finance-empty-expenses" => tr!("finance-empty-expenses"),
        _ => tr!("finance-back"),
    }
}

pub fn finance_missing(error: &ServerFnError) -> bool {
    let message = finance_error_message(error.clone());
    message.contains("not found") || message.contains("nicht gefunden")
}

pub fn finance_fetch_view(error: ServerFnError) -> AnyView {
    if finance_missing(&error) {
        view! { <FinanceNotFound/> }.into_any()
    } else {
        let message = finance_error_message(error);
        view! { <FinanceStatusPage><p class="form-error" role="alert">{message}</p></FinanceStatusPage> }
            .into_any()
    }
}

#[component]
pub fn FinanceStatusPage(children: Children) -> impl IntoView {
    let private = finance_home_href() == PRIVATE_HOME;
    view! {
        <section class="finance-detail">
            <FinanceBackLink
                href=if private { PRIVATE_HOME.to_string() } else { "/finance".to_string() }
                label_key=if private { "finance-back-to-private" } else { "finance-back-to-overview" }
            />
            <h1>{move || tr!("nav-finance")}</h1>
            {children()}
        </section>
    }
}

#[component]
pub fn FinanceLoading() -> impl IntoView {
    view! {
        <section>
            <h1>{move || tr!("nav-finance")}</h1>
            <p class="muted">{move || tr!("finance-loading")}</p>
        </section>
    }
}

#[component]
pub fn FinanceDetailLoading() -> impl IntoView {
    view! {
        <FinanceStatusPage>
            <p class="muted">{move || tr!("finance-loading")}</p>
        </FinanceStatusPage>
    }
}

pub fn finance_home_href() -> String {
    let path = leptos_router::hooks::use_location()
        .pathname
        .get_untracked();
    if path.starts_with("/finance/private") {
        PRIVATE_HOME.to_string()
    } else {
        "/finance".to_string()
    }
}

pub fn finance_error_message(error: ServerFnError) -> String {
    localize_finance_error(strip_server_error(&error.to_string()))
}

pub fn strip_server_error(message: &str) -> &str {
    message
        .strip_prefix("error running server function: ")
        .unwrap_or(message)
}

pub fn localize_finance_error(message: &str) -> String {
    match message {
        "Enter a name with 1 to 80 characters" => tr!("finance-error-name"),
        "Enter a description with 1 to 80 characters" => tr!("finance-error-description"),
        "The fee cannot be negative" => tr!("finance-error-fee-negative"),
        "Enter the fee before recording repayments" => tr!("finance-repayment-needs-fee"),
        "Each member can be added only once" => tr!("finance-error-member-once"),
        "Enter a cost greater than zero" => tr!("finance-error-cost-positive"),
        "Enter a repayment greater than zero" => tr!("finance-error-repayment-positive"),
        "Enter the fee before recording payouts" => tr!("finance-error-payout-needs-fee"),
        "The paid amount cannot be negative" => tr!("finance-error-payout-negative"),
        "Each person can have only one paid amount" => tr!("finance-error-payout-once"),
        "Choose a person from this gig settlement" => tr!("finance-error-payout-person"),
        "A gig needs at least one GbR partner" => tr!("finance-error-need-partner"),
        "Choose valid members for this gig" => tr!("finance-error-members"),
        "Each expense can be repaid only once per gig" => tr!("finance-error-repayment-once"),
        "The fee is too large" => tr!("finance-error-fee-large"),
        "Repayments cannot be higher than the fee after costs" => {
            tr!("finance-error-repayment-over-fee")
        }
        "Choose an existing expense" => tr!("finance-error-expense-missing"),
        "A repayment cannot be higher than the open amount" => {
            tr!("finance-error-repayment-over-open")
        }
        "The fee cannot be removed after payouts are saved" => tr!("finance-error-fee-locked"),
        "This gig cannot change after payouts are saved" => tr!("finance-error-gig-locked"),
        "Choose who paid this cost" => tr!("finance-error-cost-payer"),
        "Enter an amount greater than zero" => tr!("finance-error-amount-positive"),
        "The payer cannot change after a repayment" => tr!("finance-error-payer-locked"),
        "The amount cannot be lower than the repayments already made" => {
            tr!("finance-error-amount-below-repaid")
        }
        "Choose who paid this expense" => tr!("finance-error-expense-payer"),
        "This expense already has repayments and cannot be deleted" => {
            tr!("finance-delete-locked")
        }
        "Choose a PDF file" => tr!("finance-error-receipt-pdf"),
        "The PDF file must be 10 MB or smaller" => tr!("finance-error-receipt-size"),
        "Gig not found" | "Expense not found" | "Private expense not found" => {
            tr!("finance-not-found")
        }
        other => other.to_string(),
    }
}

pub fn finance_route_id() -> Memo<Option<Uuid>> {
    let params = use_params_map();
    Memo::new(move |_| {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    })
}

pub fn spawn_finance_delete<N, F, Fut>(
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    navigate: N,
    delete: F,
) where
    N: Fn(&str, leptos_router::NavigateOptions) + Clone + 'static,
    F: FnOnce() -> Fut + 'static,
    Fut: std::future::Future<Output = Result<(), ServerFnError>> + 'static,
{
    spawn_finance_delete_to(pending, error, navigate, "/finance", delete);
}

pub fn spawn_finance_delete_to<N, F, Fut>(
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    navigate: N,
    destination: &'static str,
    delete: F,
) where
    N: Fn(&str, leptos_router::NavigateOptions) + Clone + 'static,
    F: FnOnce() -> Fut + 'static,
    Fut: std::future::Future<Output = Result<(), ServerFnError>> + 'static,
{
    pending.set(true);
    error.set(None);
    leptos::task::spawn_local(async move {
        match delete().await {
            Ok(()) => navigate(destination, Default::default()),
            Err(message) => error.set(Some(finance_error_message(message))),
        }
        pending.set(false);
    });
}

pub const PRIVATE_HOME: &str = "/finance?tab=private";

#[component]
pub fn FinanceBackLink(
    href: String,
    #[prop(optional)] label_key: Option<&'static str>,
) -> impl IntoView {
    let label_key = label_key.unwrap_or("finance-back");
    view! {
        <a class="wishlist-detail-back" href=href data-testid="finance-back">{move || finance_label(label_key)}</a>
    }
}

#[component]
pub fn FinanceDeleteDialog(
    open: RwSignal<bool>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    name: String,
    title_key: &'static str,
    on_confirm: Callback<()>,
) -> impl IntoView {
    view! {
        <crate::components::confirm_dialog::ConfirmDeleteDialog
            open=open
            pending
            title=Signal::derive(move || finance_label(title_key))
            message=Signal::derive({
                let name = name.clone();
                move || tr!("finance-delete-confirm", {"name" => name.clone()})
            })
            confirm_label=Signal::derive(move || tr!("finance-delete"))
            error=Signal::derive(move || error.get())
            on_confirm=on_confirm
            dialog_test_id="finance-delete-dialog"
            confirm_test_id="finance-confirm-delete"
            cancel_test_id="finance-cancel-delete"
        />
    }
}

#[component]
pub fn FinanceFormError(error: RwSignal<Option<String>>) -> impl IntoView {
    view! {
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert" data-testid="finance-error">{move || error.get().unwrap_or_default()}</p>
        </Show>
    }
}

#[component]
pub fn FinanceField(
    #[prop(into)] error: Signal<Option<String>>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let invalid = move || error.get().is_some();
    view! {
        <div class="finance-field" class:is-invalid=invalid>
            {children.map(|children| children())}
            <Show when=invalid>
                <p class="form-error" role="alert" data-testid="finance-error">
                    {move || error.get().unwrap_or_default()}
                </p>
            </Show>
        </div>
    }
}

#[component]
pub fn FinanceNotFound() -> impl IntoView {
    view! {
        <FinanceStatusPage>
            <p class="form-error" role="alert" data-testid="finance-not-found">{move || tr!("finance-not-found")}</p>
        </FinanceStatusPage>
    }
}

#[component]
pub fn FinanceDetailHeader(
    title: String,
    date: NaiveDate,
    edit_href: String,
    edit_test_id: &'static str,
    delete_test_id: &'static str,
    on_delete: Callback<()>,
    #[prop(optional)] hide_delete: bool,
    #[prop(optional)] icon_actions: bool,
    #[prop(optional)] status_key: Option<&'static str>,
    #[prop(optional)] status_class: &'static str,
    #[prop(optional)] payer_name: Option<String>,
    #[prop(optional)] back_href: Option<String>,
    #[prop(optional)] back_label_key: Option<&'static str>,
) -> impl IntoView {
    view! {
        <FinanceBackLink
            href=back_href.unwrap_or_else(|| "/finance".to_string())
            label_key=back_label_key.unwrap_or("finance-back-to-overview")
        />
        <div class="finance-detail-header">
            <div>
                <h1>{title}</h1>
                <p class="muted">
                    {move || format_date(date)}
                    {payer_name.filter(|name| !name.is_empty()).map(|name| view! {
                        " · "
                        <span data-testid="finance-expense-payer">
                            {move || tr!("finance-paid-by-name", {"name" => name.clone()})}
                        </span>
                    })}
                    {status_key.map(|key| view! {
                        " · "
                        <span class=status_class data-testid="finance-gig-status">
                            {move || gig_status_label(key)}
                        </span>
                    })}
                </p>
            </div>
            <div class="finance-detail-actions">
                <a class="btn btn-ghost btn-sm" href=edit_href data-testid=edit_test_id
                    aria-label=move || tr!("finance-edit")
                    title=move || tr!("finance-edit")>
                    {if icon_actions {
                        view! { <EditIcon/> }.into_any()
                    } else {
                        view! { {move || tr!("finance-edit")} }.into_any()
                    }}
                </a>
                {(!hide_delete).then(|| view! {
                    <button class="btn btn-ghost btn-danger btn-sm" type="button" data-testid=delete_test_id
                        aria-label=move || tr!("finance-delete")
                        title=move || tr!("finance-delete")
                        on:click=move |_| on_delete.run(())>
                        {if icon_actions {
                            view! { <TrashIcon/> }.into_any()
                        } else {
                            view! { {move || tr!("finance-delete")} }.into_any()
                        }}
                    </button>
                })}
            </div>
        </div>
    }
}
