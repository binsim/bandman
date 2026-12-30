#[cfg(feature = "ssr")]
use crate::models::{SongCategory, SongLabel, SongMetadataOptions, WishlistSongDetails};
use crate::models::{
    SongMetadataAssignment, SongMetadataSelection, WishlistCategory, WishlistData,
    WishlistFeedback, WishlistItem, WishlistStatus,
};
use leptos::prelude::*;

#[cfg(feature = "ssr")]
fn server_error(error: impl ToString) -> ServerFnError {
    ServerFnError::new(error.to_string())
}

#[cfg(feature = "ssr")]
async fn note_song_event(
    pool: &sqlx::PgPool,
    member: &crate::models::Member,
    item_id: uuid::Uuid,
    kind: &str,
    detail: &str,
) {
    if let Ok(target) = crate::models::discussion::target_for_song(pool, item_id).await {
        crate::models::discussion::record_event(
            pool,
            target,
            member.id,
            &member.name,
            kind,
            detail,
        )
        .await;
    }
}

#[cfg(feature = "ssr")]
async fn note_medley_event(
    pool: &sqlx::PgPool,
    member: &crate::models::Member,
    medley_id: uuid::Uuid,
    kind: &str,
    detail: &str,
) {
    crate::models::discussion::record_event(
        pool,
        crate::models::ProgramEntryRef::Medley(medley_id),
        member.id,
        &member.name,
        kind,
        detail,
    )
    .await;
}

#[cfg(feature = "ssr")]
async fn note_song_label_changes(
    pool: &sqlx::PgPool,
    member: &crate::models::Member,
    item_id: uuid::Uuid,
    previous: &[SongLabel],
    next: &[SongLabel],
) {
    for detail in label_change_details(previous, next) {
        if let Ok(target) = crate::models::discussion::target_for_song(pool, item_id).await {
            crate::models::discussion::record_label_event(
                pool,
                target,
                member.id,
                &member.name,
                &detail,
            )
            .await;
        }
    }
}

#[cfg(feature = "ssr")]
async fn note_medley_label_changes(
    pool: &sqlx::PgPool,
    member: &crate::models::Member,
    medley_id: uuid::Uuid,
    previous: &[SongLabel],
    next: &[SongLabel],
) {
    for detail in label_change_details(previous, next) {
        crate::models::discussion::record_label_event(
            pool,
            crate::models::ProgramEntryRef::Medley(medley_id),
            member.id,
            &member.name,
            &detail,
        )
        .await;
    }
}

#[cfg(feature = "ssr")]
fn label_change_details(previous: &[SongLabel], next: &[SongLabel]) -> Vec<String> {
    let mut details = Vec::new();
    for label in next {
        if !previous.iter().any(|old| old.id == label.id) {
            details.push(label_change_detail("added", label));
        }
    }
    for label in previous {
        if !next.iter().any(|new| new.id == label.id) {
            details.push(label_change_detail("removed", label));
        }
    }
    details
}

#[cfg(feature = "ssr")]
fn label_change_detail(change: &str, label: &SongLabel) -> String {
    format!("{change}\n{}\n{}", label.name, label.color)
}

#[server(WishlistList, "/api")]
pub(crate) async fn wishlist_list() -> Result<WishlistData, ServerFnError> {
    wishlist_data(false).await
}

/// Wishlist, program and plan-only songs, so detail pages can open entries from any board.
#[server(WishlistDetailList, "/api")]
pub(crate) async fn wishlist_detail_list() -> Result<WishlistData, ServerFnError> {
    wishlist_data(true).await
}

#[cfg(feature = "ssr")]
async fn wishlist_data(include_all: bool) -> Result<WishlistData, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let items = if include_all {
        WishlistItem::list_all(&pool).await
    } else {
        WishlistItem::list(&pool).await
    }
    .map_err(server_error)?;
    let categories = SongCategory::list(&pool).await.map_err(server_error)?;
    let labels = crate::models::SongLabel::list(&pool)
        .await
        .map_err(server_error)?;
    Ok(WishlistData {
        items,
        metadata: SongMetadataOptions { categories, labels },
    })
}

#[server(WishlistSetStatus, "/api")]
pub(crate) async fn wishlist_set_status(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
    status: WishlistStatus,
) -> Result<WishlistStatus, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let is_admin = member.role == crate::models::MemberRole::Admin;
    let target = match (item_id, medley_id) {
        (Some(item_id), None) => crate::models::ProgramEntryRef::Song(item_id),
        (None, Some(medley_id)) => crate::models::ProgramEntryRef::Medley(medley_id),
        _ => return Err(ServerFnError::new("Choose a song or a medley")),
    };
    match target {
        crate::models::ProgramEntryRef::Song(item_id) => {
            let saved = WishlistItem::set_song_status(&pool, item_id, status, member.id, is_admin)
                .await
                .map_err(server_error)?;
            note_song_event(&pool, &member, item_id, "status", &saved.to_string()).await;
            Ok(saved)
        }
        crate::models::ProgramEntryRef::Medley(medley_id) => {
            let saved =
                WishlistItem::set_medley_status(&pool, medley_id, status, member.id, is_admin)
                    .await
                    .map_err(server_error)?;
            note_medley_event(&pool, &member, medley_id, "status", &saved.to_string()).await;
            Ok(saved)
        }
    }
}

#[server(WishlistSetFeedback, "/api")]
pub(crate) async fn wishlist_set_feedback(
    item_id: uuid::Uuid,
    category: Option<WishlistCategory>,
) -> Result<Option<WishlistFeedback>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::set_feedback(&pool, item_id, member.id, category)
        .await
        .map_err(server_error)
}

#[server(WishlistCreateMedley, "/api")]
pub(crate) async fn wishlist_create_medley(
    item_ids: Vec<uuid::Uuid>,
    name: String,
    category_id: Option<uuid::Uuid>,
) -> Result<uuid::Uuid, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::create_medley_with_category(&pool, &item_ids, &name, member.id, category_id)
        .await
        .map_err(server_error)
}

#[server(WishlistMoveCategory, "/api")]
pub(crate) async fn wishlist_move_category(
    item_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::move_category(&pool, item_id, category_id)
        .await
        .map_err(server_error)?;
    note_song_event(&pool, &member, item_id, "category", "").await;
    Ok(())
}

#[server(WishlistUpdateMedley, "/api")]
pub(crate) async fn wishlist_update_medley(
    medley_id: uuid::Uuid,
    item_ids: Vec<uuid::Uuid>,
    name: String,
    metadata: Option<SongMetadataSelection>,
) -> Result<SongMetadataAssignment, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let assignment = WishlistItem::update_medley_with_metadata(
        &pool,
        medley_id,
        &item_ids,
        &name,
        member.id,
        member.role == crate::models::MemberRole::Admin,
        metadata.unwrap_or_default(),
    )
    .await
    .map_err(server_error)?;
    note_medley_event(&pool, &member, medley_id, "medley_songs", "").await;
    Ok(assignment)
}

#[server(WishlistDisbandMedley, "/api")]
pub(crate) async fn wishlist_disband_medley(medley_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::disband_medley(
        &pool,
        medley_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(server_error)
}

#[server(WishlistRenameMedley, "/api")]
pub(crate) async fn wishlist_rename_medley(
    medley_id: uuid::Uuid,
    name: String,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::update_medley_name(&pool, medley_id, &name)
        .await
        .map_err(server_error)?;
    note_medley_event(&pool, &member, medley_id, "title", name.trim()).await;
    Ok(())
}

#[server(WishlistMoveToProgram, "/api")]
pub(crate) async fn wishlist_move_to_program(item_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    if crate::models::WishlistItem::is_plan_only(&pool, item_id)
        .await
        .map_err(server_error)?
    {
        return Err(ServerFnError::new("This song exists only on the plan"));
    }
    crate::models::program::move_song(&pool, item_id)
        .await
        .map_err(server_error)?;
    note_song_event(&pool, &member, item_id, "program", "").await;
    Ok(())
}

#[server(WishlistMoveMedleyToProgram, "/api")]
pub(crate) async fn wishlist_move_medley_to_program(
    medley_id: uuid::Uuid,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::program::move_medley(&pool, medley_id)
        .await
        .map_err(server_error)?;
    note_medley_event(&pool, &member, medley_id, "program", "").await;
    Ok(())
}

#[server(WishlistUpdateMedleyLabels, "/api")]
pub(crate) async fn wishlist_update_medley_labels(
    medley_id: uuid::Uuid,
    label_ids: Option<Vec<uuid::Uuid>>,
) -> Result<SongMetadataAssignment, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let previous = WishlistItem::medley_metadata_assignment(&pool, medley_id)
        .await
        .map_err(server_error)?;
    let assignment =
        WishlistItem::update_medley_labels(&pool, medley_id, &label_ids.unwrap_or_default())
            .await
            .map_err(server_error)?;
    note_medley_label_changes(
        &pool,
        &member,
        medley_id,
        &previous.labels,
        &assignment.labels,
    )
    .await;
    Ok(assignment)
}

#[server(WishlistCreateWithMetadata, "/api")]
pub(super) async fn wishlist_create_with_metadata(
    title: String,
    artist: String,
    link: String,
    tempo: String,
    musical_key: String,
    category_id: Option<uuid::Uuid>,
    label_ids: Option<Vec<uuid::Uuid>>,
) -> Result<WishlistItem, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let link_title = resolve_link_title(&link).await;
    let tempo = parse_wishlist_tempo(&tempo)?;
    let label_ids = label_ids.unwrap_or_default();
    WishlistItem::create_with_song_metadata(
        &pool,
        WishlistSongDetails {
            title: &title,
            artist: Some(&artist),
            link: Some(&link),
            link_title: link_title.as_deref(),
            tempo,
            musical_key: Some(&musical_key),
        },
        &[],
        WishlistCategory::Song,
        member.id,
        &member.name,
        category_id,
        &label_ids,
    )
    .await
    .map_err(server_error)
}

#[server(WishlistDelete, "/api")]
pub(crate) async fn wishlist_delete(item_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::delete(
        &pool,
        item_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(server_error)
}

#[server(WishlistUpdateSongInformation, "/api")]
pub(crate) async fn wishlist_update_song_information(
    item_id: uuid::Uuid,
    link: String,
    tempo: String,
    musical_key: String,
) -> Result<WishlistItem, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let link_title = resolve_link_title(&link).await;
    let tempo = parse_wishlist_tempo(&tempo)?;
    let updated = WishlistItem::update_song_information(
        &pool,
        item_id,
        Some(&link),
        link_title.as_deref(),
        tempo,
        Some(&musical_key),
    )
    .await
    .map_err(server_error)?;
    note_song_event(&pool, &member, item_id, "song_info", "").await;
    Ok(updated)
}

#[server(WishlistUpdateSongTitle, "/api")]
pub(crate) async fn wishlist_update_song_title(
    item_id: uuid::Uuid,
    title: String,
    artist: String,
) -> Result<WishlistItem, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let updated = WishlistItem::update_song_title(
        &pool,
        item_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
        &title,
        Some(&artist),
    )
    .await
    .map_err(server_error)?;
    note_song_event(&pool, &member, item_id, "title", updated.title.as_str()).await;
    Ok(updated)
}

#[server(WishlistUpdateSongLabels, "/api")]
pub(crate) async fn wishlist_update_song_labels(
    item_id: uuid::Uuid,
    label_ids: Option<Vec<uuid::Uuid>>,
) -> Result<SongMetadataAssignment, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let previous = WishlistItem::song_metadata_assignment(&pool, item_id)
        .await
        .map_err(server_error)?;
    let assignment =
        WishlistItem::update_song_labels(&pool, item_id, &label_ids.unwrap_or_default())
            .await
            .map_err(server_error)?;
    note_song_label_changes(
        &pool,
        &member,
        item_id,
        &previous.labels,
        &assignment.labels,
    )
    .await;
    Ok(assignment)
}

#[cfg(feature = "ssr")]
#[derive(serde::Deserialize)]
struct YoutubeOembed {
    title: String,
}

#[cfg(feature = "ssr")]
async fn resolve_link_title(link: &str) -> Option<String> {
    let url = reqwest::Url::parse(link).ok()?;
    if !matches!(
        url.host_str(),
        Some(
            "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
        )
    ) {
        return None;
    }

    let response = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
    {
        Ok(client) => {
            client
                .get("https://www.youtube.com/oembed")
                .query(&[("url", link), ("format", "json")])
                .send()
                .await
        }
        Err(error) => {
            tracing::warn!(%error, "Could not build YouTube metadata client");
            return None;
        }
    };

    match response {
        Ok(response) if response.status().is_success() => {
            match response.json::<YoutubeOembed>().await {
                Ok(metadata) if !metadata.title.trim().is_empty() => {
                    Some(metadata.title.trim().chars().take(200).collect())
                }
                Ok(_) => None,
                Err(error) => {
                    tracing::warn!(%error, "Could not decode YouTube link metadata");
                    None
                }
            }
        }
        Ok(response) => {
            tracing::warn!(status = %response.status(), "Could not fetch YouTube link metadata");
            None
        }
        Err(error) => {
            tracing::warn!(%error, "Could not fetch YouTube link metadata");
            None
        }
    }
}

#[cfg(feature = "ssr")]
fn parse_wishlist_tempo(value: &str) -> Result<Option<i32>, ServerFnError> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<i32>()
        .map(Some)
        .map_err(|_| ServerFnError::new("Tempo must be a whole number of BPM"))
}
