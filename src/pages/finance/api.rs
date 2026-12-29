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
    let (pool, member) = finance_member().await?;
    finance_result(FinanceGig::overview(&pool, member.id, year).await)
}

#[server(FinanceGigForm, "/api")]
pub async fn finance_gig_form(gig_id: Option<Uuid>) -> Result<GigFormData, ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceGig::form_data(&pool, gig_id).await)
}

#[server(FinanceExpenseForm, "/api")]
pub async fn finance_expense_form(
    expense_id: Option<Uuid>,
) -> Result<ExpenseFormData, ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceExpense::form_data(&pool, expense_id).await)
}

#[server(FinanceGigLoad, "/api")]
pub async fn finance_gig(gig_id: Uuid) -> Result<GigDetail, ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceGig::get(&pool, gig_id).await)
}

#[server(FinanceSaveGig, "/api", input = Json)]
pub async fn finance_save_gig(draft: GigDraft) -> Result<Uuid, ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceGig::save(&pool, &draft).await)
}

#[server(FinanceSaveGigPayouts, "/api", input = Json)]
pub async fn finance_save_gig_payouts(
    gig_id: Uuid,
    payouts: Vec<GigPayoutDraft>,
) -> Result<(), ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceGig::save_payouts(&pool, gig_id, &payouts).await)
}

#[server(FinanceDeleteGig, "/api")]
pub async fn finance_delete_gig(gig_id: Uuid) -> Result<(), ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceGig::delete(&pool, gig_id).await)
}

#[server(FinanceExpenseLoad, "/api")]
pub async fn finance_expense(expense_id: Uuid) -> Result<ExpenseDetail, ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceExpense::get(&pool, expense_id).await)
}

#[server(FinanceSaveExpense, "/api", input = Json)]
pub async fn finance_save_expense(draft: ExpenseDraft) -> Result<Uuid, ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceExpense::save(&pool, &draft).await)
}

#[server(FinanceDeleteExpense, "/api")]
pub async fn finance_delete_expense(expense_id: Uuid) -> Result<(), ServerFnError> {
    let (pool, _) = finance_member().await?;
    finance_result(FinanceExpense::delete(&pool, expense_id).await)
}

#[server(FinancePrivateOverviewLoad, "/api")]
pub async fn finance_private_overview(year: i32) -> Result<PrivateOverview, ServerFnError> {
    let (pool, member) = finance_member().await?;
    finance_result(FinancePrivate::overview(&pool, member.id, year).await)
}

#[server(FinancePrivateExpenseLoad, "/api")]
pub async fn finance_private_expense(
    expense_id: Uuid,
) -> Result<PrivateExpenseDetail, ServerFnError> {
    let (pool, member) = finance_member().await?;
    finance_result(FinancePrivate::get(&pool, member.id, expense_id).await)
}

#[server(FinanceSavePrivateExpense, "/api", input = Json)]
pub async fn finance_save_private_expense(
    draft: PrivateExpenseDraft,
) -> Result<Uuid, ServerFnError> {
    let (pool, member) = finance_member().await?;
    finance_result(FinancePrivate::save(&pool, member.id, &draft).await)
}

#[server(FinanceDeletePrivateExpense, "/api")]
pub async fn finance_delete_private_expense(expense_id: Uuid) -> Result<(), ServerFnError> {
    let (pool, member) = finance_member().await?;
    finance_result(FinancePrivate::delete(&pool, member.id, expense_id).await)
}

#[cfg(feature = "ssr")]
async fn finance_member() -> Result<(sqlx::PgPool, crate::models::Member), ServerFnError> {
    Ok((
        expect_context::<crate::state::AppState>().pool,
        crate::auth::session::require_finance_member().await?,
    ))
}

#[cfg(feature = "ssr")]
fn finance_result<T, E: std::fmt::Display>(result: Result<T, E>) -> Result<T, ServerFnError> {
    result.map_err(|error| ServerFnError::new(error.to_string()))
}
