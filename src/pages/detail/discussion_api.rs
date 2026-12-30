use crate::models::DiscussionThread;
#[cfg(feature = "ssr")]
use crate::models::ProgramEntryRef;
use leptos::prelude::*;

#[cfg(feature = "ssr")]
fn server_error(error: impl ToString) -> ServerFnError {
    ServerFnError::new(error.to_string())
}

#[cfg(feature = "ssr")]
fn parse_target(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
) -> Result<ProgramEntryRef, ServerFnError> {
    match (item_id, medley_id) {
        (Some(id), None) => Ok(ProgramEntryRef::Song(id)),
        (None, Some(id)) => Ok(ProgramEntryRef::Medley(id)),
        _ => Err(ServerFnError::new("Choose a song or a medley")),
    }
}

#[server(WishlistDiscussion, "/api")]
pub(crate) async fn wishlist_discussion(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
) -> Result<DiscussionThread, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let target = parse_target(item_id, medley_id)?;
    let mut thread = crate::models::discussion::load_thread(&pool, target)
        .await
        .map_err(server_error)?;
    for comment in &mut thread.comments {
        if !comment.deleted {
            comment.html =
                super::comment_markdown::render_comment(&comment.body, &thread.mention_names);
        }
    }
    Ok(thread)
}

#[server(WishlistEditComment, "/api")]
pub(crate) async fn wishlist_edit_comment(
    comment_id: uuid::Uuid,
    body: String,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::discussion::edit_comment(&pool, comment_id, member.id, &body)
        .await
        .map_err(server_error)
}

#[server(WishlistDeleteComment, "/api")]
pub(crate) async fn wishlist_delete_comment(comment_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::discussion::delete_comment(
        &pool,
        comment_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(server_error)
}

#[server(WishlistSetThreadResolved, "/api")]
pub(crate) async fn wishlist_set_thread_resolved(
    comment_id: uuid::Uuid,
    resolved: bool,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    crate::models::discussion::set_thread_resolved(&pool, comment_id, resolved)
        .await
        .map_err(server_error)
}

#[server(WishlistPageFiles, "/api")]
pub(crate) async fn wishlist_page_files(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
) -> Result<Vec<crate::models::PageFile>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let target = parse_target(item_id, medley_id)?;
    crate::models::page_files::list_files(&pool, target)
        .await
        .map_err(server_error)
}

#[server(WishlistDeletePageFile, "/api")]
pub(crate) async fn wishlist_delete_page_file(file_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::page_files::delete_file(
        &pool,
        file_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(server_error)
}
