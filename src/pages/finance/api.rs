use crate::models::{
    ExpenseDetail, ExpenseDraft, ExpenseFormData, FinanceOverview, GigDetail, GigDraft,
    GigFormData, GigPayoutDraft, PrivateExpenseDetail, PrivateExpenseDraft, PrivateOverview,
};
#[cfg(feature = "ssr")]
use crate::models::{FinanceExpense, FinanceGig, FinancePrivate};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use uuid::Uuid;

#[server(FinanceOverviewLoad, "/api")]
pub async fn finance_overview(year: i32) -> Result<FinanceOverview, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_finance_member().await?;
    FinanceGig::overview(&pool, member.id, year)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceGigForm, "/api")]
pub async fn finance_gig_form(gig_id: Option<Uuid>) -> Result<GigFormData, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceGig::form_data(&pool, gig_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceExpenseForm, "/api")]
pub async fn finance_expense_form(
    expense_id: Option<Uuid>,
) -> Result<ExpenseFormData, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceExpense::form_data(&pool, expense_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceGigLoad, "/api")]
pub async fn finance_gig(gig_id: Uuid) -> Result<GigDetail, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceGig::get(&pool, gig_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceSaveGig, "/api", input = Json)]
pub async fn finance_save_gig(draft: GigDraft) -> Result<Uuid, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceGig::save(&pool, &draft)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceSaveGigPayouts, "/api", input = Json)]
pub async fn finance_save_gig_payouts(
    gig_id: Uuid,
    payouts: Vec<GigPayoutDraft>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceGig::save_payouts(&pool, gig_id, &payouts)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceDeleteGig, "/api")]
pub async fn finance_delete_gig(gig_id: Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceGig::delete(&pool, gig_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceExpenseLoad, "/api")]
pub async fn finance_expense(expense_id: Uuid) -> Result<ExpenseDetail, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceExpense::get(&pool, expense_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceSaveExpense, "/api", input = Json)]
pub async fn finance_save_expense(draft: ExpenseDraft) -> Result<Uuid, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceExpense::save(&pool, &draft)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceDeleteExpense, "/api")]
pub async fn finance_delete_expense(expense_id: Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_finance_member().await?;
    FinanceExpense::delete(&pool, expense_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinancePrivateOverviewLoad, "/api")]
pub async fn finance_private_overview(year: i32) -> Result<PrivateOverview, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_finance_member().await?;
    FinancePrivate::overview(&pool, member.id, year)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinancePrivateExpenseLoad, "/api")]
pub async fn finance_private_expense(
    expense_id: Uuid,
) -> Result<PrivateExpenseDetail, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_finance_member().await?;
    FinancePrivate::get(&pool, member.id, expense_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceSavePrivateExpense, "/api", input = Json)]
pub async fn finance_save_private_expense(
    draft: PrivateExpenseDraft,
) -> Result<Uuid, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_finance_member().await?;
    FinancePrivate::save(&pool, member.id, &draft)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(FinanceDeletePrivateExpense, "/api")]
pub async fn finance_delete_private_expense(expense_id: Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_finance_member().await?;
    FinancePrivate::delete(&pool, member.id, expense_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}
