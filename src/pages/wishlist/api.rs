#[cfg(feature = "ssr")]
use crate::models::{SongCategory, SongMetadataOptions, WishlistItem};
use crate::models::{
    SongMetadataAssignment, SongMetadataSelection, WishlistCategory, WishlistData, WishlistFeedback,
};
use leptos::prelude::*;

#[server(WishlistList, "/api")]
pub(super) async fn wishlist_list() -> Result<WishlistData, ServerFnError> {
    wishlist_data(false).await
}

/// Wishlist, program and plan-only songs, so detail pages can open entries from any board.
#[server(WishlistDetailList, "/api")]
pub(super) async fn wishlist_detail_list() -> Result<WishlistData, ServerFnError> {
    wishlist_data(true).await
}

#[cfg(feature = "ssr")]
async fn wishlist_data(include_program: bool) -> Result<WishlistData, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let items = if include_program {
        WishlistItem::list_all(&pool).await
    } else {
        WishlistItem::list(&pool).await
    }
    .map_err(|error| ServerFnError::new(error.to_string()))?;
    let categories = SongCategory::list(&pool)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))?;
    let labels = crate::models::SongLabel::list(&pool)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))?;
    Ok(WishlistData {
        items,
        metadata: SongMetadataOptions { categories, labels },
    })
}

#[server(WishlistSetFeedback, "/api")]
pub(super) async fn wishlist_set_feedback(
    item_id: uuid::Uuid,
    category: Option<WishlistCategory>,
) -> Result<Option<WishlistFeedback>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::set_feedback(&pool, item_id, member.id, category)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistCreateMedley, "/api")]
pub(super) async fn wishlist_create_medley(
    item_ids: Vec<uuid::Uuid>,
    name: String,
    category_id: Option<uuid::Uuid>,
) -> Result<uuid::Uuid, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::create_medley_with_category(&pool, &item_ids, &name, member.id, category_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistMoveCategory, "/api")]
pub(super) async fn wishlist_move_category(
    item_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    WishlistItem::move_category(&pool, item_id, category_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistAddMedleyItems, "/api")]
pub(super) async fn wishlist_add_medley_items(
    medley_id: uuid::Uuid,
    item_ids: Vec<uuid::Uuid>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    WishlistItem::add_medley_items(&pool, medley_id, &item_ids)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistUpdateMedley, "/api")]
pub(super) async fn wishlist_update_medley(
    medley_id: uuid::Uuid,
    item_ids: Vec<uuid::Uuid>,
    name: String,
    metadata: Option<SongMetadataSelection>,
) -> Result<SongMetadataAssignment, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::update_medley_with_metadata(
        &pool,
        medley_id,
        &item_ids,
        &name,
        member.id,
        member.role == crate::models::MemberRole::Admin,
        metadata.unwrap_or_default(),
    )
    .await
    .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistRemoveMedleyItem, "/api")]
pub(super) async fn wishlist_remove_medley_item(
    medley_id: uuid::Uuid,
    item_id: uuid::Uuid,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    WishlistItem::remove_medley_item(&pool, medley_id, item_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistMoveMedleyItem, "/api")]
pub(super) async fn wishlist_move_medley_item(
    medley_id: uuid::Uuid,
    item_id: uuid::Uuid,
    position_delta: i32,
) -> Result<Vec<uuid::Uuid>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    WishlistItem::move_medley_item(&pool, medley_id, item_id, position_delta)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistDisbandMedley, "/api")]
pub(super) async fn wishlist_disband_medley(medley_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::disband_medley(
        &pool,
        medley_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistRenameMedley, "/api")]
pub(super) async fn wishlist_rename_medley(
    medley_id: uuid::Uuid,
    name: String,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    WishlistItem::update_medley_name(&pool, medley_id, &name)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistMoveToProgram, "/api")]
pub(super) async fn wishlist_move_to_program(item_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    if crate::models::WishlistItem::is_plan_only(&pool, item_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))?
    {
        return Err(ServerFnError::new("This song exists only on the plan"));
    }
    crate::models::program::move_song(&pool, item_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistMoveMedleyToProgram, "/api")]
pub(super) async fn wishlist_move_medley_to_program(
    medley_id: uuid::Uuid,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    crate::models::program::move_medley(&pool, medley_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistUpdateMedleyLabels, "/api")]
pub(super) async fn wishlist_update_medley_labels(
    medley_id: uuid::Uuid,
    label_ids: Option<Vec<uuid::Uuid>>,
) -> Result<SongMetadataAssignment, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    WishlistItem::update_medley_labels(&pool, medley_id, &label_ids.unwrap_or_default())
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}
