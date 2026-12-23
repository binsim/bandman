#[cfg(feature = "ssr")]
use crate::models::program;
use crate::models::{ProgramData, ProgramRound, ProgramRoundLayout};
use leptos::prelude::*;

#[cfg(feature = "ssr")]
fn server_error(error: impl ToString) -> ServerFnError {
    ServerFnError::new(error.to_string())
}

#[server(ProgramList, "/api")]
pub(super) async fn program_list() -> Result<ProgramData, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let (items, rounds) = program::list(&pool).await.map_err(server_error)?;
    let categories = crate::models::SongCategory::list(&pool)
        .await
        .map_err(server_error)?;
    Ok(ProgramData {
        items,
        rounds,
        categories,
    })
}

#[server(ProgramCreateRound, "/api")]
pub(super) async fn program_create_round(
    category_id: Option<uuid::Uuid>,
    // Form encoding sends an empty name as a missing field.
    #[server(default)] name: Option<String>,
) -> Result<ProgramRound, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    program::create_round(&pool, category_id, name.as_deref())
        .await
        .map_err(server_error)
}

#[server(ProgramRenameRound, "/api")]
pub(super) async fn program_rename_round(
    round_id: uuid::Uuid,
    // Form encoding sends an empty name as a missing field.
    #[server(default)] name: Option<String>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    program::rename_round(&pool, round_id, name.as_deref())
        .await
        .map_err(server_error)
}

#[server(ProgramDeleteRound, "/api")]
pub(super) async fn program_delete_round(round_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    program::delete_round(&pool, round_id)
        .await
        .map_err(server_error)
}

#[server(ProgramSaveLayout, "/api")]
pub(super) async fn program_save_layout(
    category_id: Option<uuid::Uuid>,
    rounds: Option<Vec<ProgramRoundLayout>>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    program::save_layout(&pool, category_id, &rounds.unwrap_or_default())
        .await
        .map_err(server_error)
}
