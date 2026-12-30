#[cfg(feature = "ssr")]
use crate::models::plan;
use crate::models::{PlanData, PlanEntry, PlanSection, ProgramEntryRef};
use leptos::prelude::*;

#[cfg(feature = "ssr")]
fn server_error(error: impl ToString) -> ServerFnError {
    ServerFnError::new(error.to_string())
}

#[server(PlanList, "/api")]
pub(super) async fn plan_list() -> Result<PlanData, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let entries = plan::list(&pool).await.map_err(server_error)?;
    let catalog = crate::models::WishlistItem::list_catalog(&pool)
        .await
        .map_err(server_error)?;
    Ok(PlanData { entries, catalog })
}

#[server(PlanAddEntry, "/api")]
pub(super) async fn plan_add_entry(
    entry: ProgramEntryRef,
    section: PlanSection,
) -> Result<PlanEntry, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    plan::add_entry(&pool, entry, section)
        .await
        .map_err(server_error)
}

#[server(PlanAddSpecial, "/api")]
pub(super) async fn plan_add_special(
    title: String,
    #[server(default)] artist: Option<String>,
    #[server(default)] link: Option<String>,
    section: PlanSection,
) -> Result<PlanEntry, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    plan::add_special(
        &pool,
        &title,
        artist.as_deref(),
        link.as_deref(),
        section,
        member.id,
        &member.name,
    )
    .await
    .map_err(server_error)
}

#[server(PlanDisposeItem, "/api")]
pub(super) async fn plan_dispose_item(
    item_id: uuid::Uuid,
    delete_song: bool,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    plan::dispose_plan_item(&pool, item_id, delete_song)
        .await
        .map_err(server_error)?;
    if !delete_song {
        crate::models::discussion::record_event(
            &pool,
            ProgramEntryRef::Song(item_id),
            member.id,
            &member.name,
            "program",
            "",
        )
        .await;
    }
    Ok(())
}

#[server(PlanMoveEntry, "/api")]
pub(super) async fn plan_move_entry(
    entry_id: uuid::Uuid,
    section: PlanSection,
    #[server(default)] before_id: Option<uuid::Uuid>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    plan::move_entry(&pool, entry_id, section, before_id)
        .await
        .map_err(server_error)
}

#[server(PlanSetNote, "/api")]
pub(super) async fn plan_set_note(
    entry_id: uuid::Uuid,
    #[server(default)] note: Option<String>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    plan::set_entry_note(&pool, entry_id, note.as_deref())
        .await
        .map_err(server_error)
}

#[server(PlanRemoveEntry, "/api")]
pub(super) async fn plan_remove_entry(entry_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    plan::remove_entry(&pool, entry_id)
        .await
        .map_err(server_error)
}

#[server(PlanFinishEntry, "/api")]
pub(super) async fn plan_finish_entry(entry_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    if let Some(target) = plan::finish_entry(&pool, entry_id)
        .await
        .map_err(server_error)?
    {
        crate::models::discussion::record_event(
            &pool,
            target,
            member.id,
            &member.name,
            "program",
            "",
        )
        .await;
    }
    Ok(())
}
