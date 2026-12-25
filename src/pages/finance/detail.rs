use super::money::format_date;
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

pub fn finance_fetch_view(error: ServerFnError) -> AnyView {
    let message = error.to_string();
    if message.contains("not found") {
        view! { <FinanceNotFound/> }.into_any()
    } else {
        view! { <p class="form-error" role="alert">{message}</p> }.into_any()
    }
}

pub fn finance_route_id() -> Memo<Option<Uuid>> {
    let params = use_params_map();
    Memo::new(move |_| {
        params.with(|params| params.get("id").and_then(|id| Uuid::parse_str(&id).ok()))
    })
}

#[component]
pub fn FinanceNotFound() -> impl IntoView {
    view! {
        <p class="form-error" data-testid="finance-not-found">{move || tr!("finance-not-found")}</p>
    }
}

#[component]
pub fn FinanceDetailHeader(
    title: String,
    date: NaiveDate,
    edit_href: String,
    edit_test_id: &'static str,
    delete_test_id: &'static str,
    delete_disabled: bool,
    on_delete: Callback<()>,
    #[prop(optional)] status_key: Option<&'static str>,
    #[prop(optional)] status_class: &'static str,
) -> impl IntoView {
    view! {
        <a class="finance-back" href="/finance" data-testid="finance-back">{move || tr!("finance-back")}</a>
        <div class="finance-detail-header">
            <div>
                <h1>{title}</h1>
                <p class="muted">
                    {format_date(date)}
                    {status_key.map(|key| view! {
                        " · "
                        <span class=status_class data-testid="finance-gig-status">{move || gig_status_label(key)}</span>
                    })}
                </p>
            </div>
            <div class="finance-detail-actions">
                <a class="btn btn-ghost" href=edit_href data-testid=edit_test_id>
                    {move || tr!("finance-edit")}
                </a>
                <button class="btn btn-ghost btn-danger" type="button" data-testid=delete_test_id
                    disabled=delete_disabled
                    on:click=move |_| on_delete.run(())>
                    {move || tr!("finance-delete")}
                </button>
            </div>
        </div>
    }
}
