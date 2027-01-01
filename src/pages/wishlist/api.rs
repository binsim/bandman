#[cfg(feature = "ssr")]
use crate::models::{
    LabelChange, Member, MemberRole, ProgramEntryRef, SongCategory, SongLabel, SongMetadataOptions,
    WishlistSongDetails, discussion,
};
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
async fn note_event(
    pool: &sqlx::PgPool,
    member: &Member,
    target: ProgramEntryRef,
    kind: &str,
    detail: &str,
) {
    discussion::record_event(pool, target, member.id, &member.name, kind, detail).await;
}

#[cfg(feature = "ssr")]
async fn note_label_changes(
    pool: &sqlx::PgPool,
    member: &Member,
    target: ProgramEntryRef,
    previous: &[SongLabel],
    next: &[SongLabel],
) {
    for (added, labels, others) in [(true, next, previous), (false, previous, next)] {
        for label in labels {
            if others.iter().any(|other| other.id == label.id) {
                continue;
            }
            discussion::record_label_event(
                pool,
                target,
                member.id,
                &member.name,
                &LabelChange {
                    added,
                    name: label.name.clone(),
                    color: label.color.clone(),
                },
            )
            .await;
        }
    }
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
    let labels = SongLabel::list(&pool).await.map_err(server_error)?;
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
    let is_admin = member.role == MemberRole::Admin;
    let target = discussion::target_from_ids(item_id, medley_id)
        .map_err(|_| ServerFnError::new("Choose a song or a medley"))?;
    let (previous, saved) = match target {
        ProgramEntryRef::Song(item_id) => {
            WishlistItem::set_song_status(&pool, item_id, status, member.id, is_admin).await
        }
        ProgramEntryRef::Medley(medley_id) => {
            WishlistItem::set_medley_status(&pool, medley_id, status, member.id, is_admin).await
        }
    }
    .map_err(server_error)?;
    discussion::record_status_event(
        &pool,
        target,
        member.id,
        &member.name,
        &previous,
        &saved.to_string(),
    )
    .await;
    Ok(saved)
}

#[server(WishlistUpdateDescription, "/api")]
pub(crate) async fn wishlist_update_description(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
    description: String,
) -> Result<String, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let is_admin = member.role == MemberRole::Admin;
    let target = discussion::target_from_ids(item_id, medley_id)
        .map_err(|_| ServerFnError::new("Choose a song or a medley"))?;
    let previous_list = if let ProgramEntryRef::Medley(medley_id) = target {
        Some(
            crate::models::wishlist::medley_list_snapshot(&pool, medley_id)
                .await
                .map_err(server_error)?,
        )
    } else {
        None
    };
    let (saved, changed) = match target {
        ProgramEntryRef::Song(item_id) => {
            WishlistItem::set_song_description(
                &pool,
                item_id,
                &description,
                member.id,
                &member.name,
                is_admin,
            )
            .await
        }
        ProgramEntryRef::Medley(medley_id) => {
            WishlistItem::set_medley_description(
                &pool,
                medley_id,
                &description,
                member.id,
                &member.name,
                is_admin,
            )
            .await
        }
    }
    .map_err(server_error)?;
    if changed {
        if let (ProgramEntryRef::Medley(medley_id), Some(previous)) = (target, previous_list) {
            crate::models::wishlist::record_medley_list_revision(
                &pool,
                medley_id,
                &previous,
                member.id,
                &member.name,
            )
            .await
            .map_err(server_error)?;
        }
        discussion::mark_open_in_progress(&pool, target, member.id, &member.name).await;
    }
    Ok(saved)
}

#[server(WishlistDescriptionRevisions, "/api")]
pub(crate) async fn wishlist_description_revisions(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
) -> Result<Vec<crate::models::DescriptionRevision>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    discussion::target_from_ids(item_id, medley_id)
        .map_err(|_| ServerFnError::new("Choose a song or a medley"))?;
    crate::models::wishlist::description_revisions(&pool, item_id, medley_id)
        .await
        .map_err(server_error)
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
    label_ids: Option<Vec<uuid::Uuid>>,
    #[server(default)] description: String,
    #[server(default)] transitions: Vec<String>,
) -> Result<uuid::Uuid, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let is_admin = member.role == MemberRole::Admin;
    let medley_id = WishlistItem::create_medley_with_category(
        &pool,
        &item_ids,
        &name,
        member.id,
        category_id,
        &label_ids.unwrap_or_default(),
    )
    .await
    .map_err(server_error)?;
    if !description.trim().is_empty() {
        WishlistItem::set_medley_description(
            &pool,
            medley_id,
            &description,
            member.id,
            &member.name,
            is_admin,
        )
        .await
        .map_err(server_error)?;
    }
    for (index, body) in transitions.iter().enumerate() {
        let Some(from_item_id) = item_ids.get(index).copied() else {
            break;
        };
        if body.trim().is_empty() {
            continue;
        }
        crate::models::wishlist::set_medley_transition(
            &pool,
            medley_id,
            from_item_id,
            item_ids.get(index + 1).copied(),
            body,
            member.id,
            is_admin,
        )
        .await
        .map_err(server_error)?;
    }
    Ok(medley_id)
}

#[server(WishlistMedleyTransitions, "/api")]
pub(crate) async fn wishlist_medley_transitions(
    medley_id: uuid::Uuid,
) -> Result<Vec<crate::models::MedleyTransition>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    crate::models::wishlist::medley_transitions(&pool, medley_id)
        .await
        .map_err(server_error)
}

#[server(WishlistUpdateMedleyTransition, "/api")]
pub(crate) async fn wishlist_update_medley_transition(
    medley_id: uuid::Uuid,
    from_item_id: uuid::Uuid,
    #[server(default)] to_item_id: Option<uuid::Uuid>,
    body: String,
) -> Result<String, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let previous = crate::models::wishlist::medley_list_snapshot(&pool, medley_id)
        .await
        .map_err(server_error)?;
    let saved = crate::models::wishlist::set_medley_transition(
        &pool,
        medley_id,
        from_item_id,
        to_item_id,
        &body,
        member.id,
        member.role == MemberRole::Admin,
    )
    .await
    .map_err(server_error)?;
    crate::models::wishlist::record_medley_list_revision(
        &pool,
        medley_id,
        &previous,
        member.id,
        &member.name,
    )
    .await
    .map_err(server_error)?;
    discussion::mark_open_in_progress(
        &pool,
        ProgramEntryRef::Medley(medley_id),
        member.id,
        &member.name,
    )
    .await;
    Ok(saved)
}

#[server(WishlistMoveCategory, "/api")]
pub(crate) async fn wishlist_move_category(
    item_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let previous = WishlistItem::song_metadata_assignment(&pool, item_id)
        .await
        .map_err(server_error)?
        .category
        .map(|category| category.name)
        .unwrap_or_default();
    WishlistItem::move_category(&pool, item_id, category_id)
        .await
        .map_err(server_error)?;
    let category_name = WishlistItem::song_metadata_assignment(&pool, item_id)
        .await
        .map_err(server_error)?
        .category
        .map(|category| category.name)
        .unwrap_or_default();
    note_event(
        &pool,
        &member,
        ProgramEntryRef::Song(item_id),
        "category",
        &format!("{previous}\n{category_name}\n"),
    )
    .await;
    Ok(())
}

#[server(WishlistUpdateMedley, "/api")]
pub(crate) async fn wishlist_update_medley(
    medley_id: uuid::Uuid,
    item_ids: Vec<uuid::Uuid>,
    name: String,
    metadata: Option<SongMetadataSelection>,
    #[server(default)] description: Option<String>,
    #[server(default)] notes: Option<Vec<String>>,
) -> Result<SongMetadataAssignment, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let is_admin = member.role == MemberRole::Admin;
    let previous = crate::models::wishlist::medley_list_snapshot(&pool, medley_id)
        .await
        .map_err(server_error)?;
    let previous_ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT wishlist_item_id FROM wishlist_medley_items WHERE medley_id = $1 ORDER BY position",
    )
    .bind(medley_id)
    .fetch_all(&pool)
    .await
    .map_err(server_error)?;
    let assignment = WishlistItem::update_medley_with_metadata(
        &pool,
        medley_id,
        &item_ids,
        &name,
        member.id,
        is_admin,
        metadata.unwrap_or_default(),
    )
    .await
    .map_err(server_error)?;
    let mut flow_changed = false;
    if let Some(description) = description {
        let (_, changed) = WishlistItem::set_medley_description(
            &pool,
            medley_id,
            &description,
            member.id,
            &member.name,
            is_admin,
        )
        .await
        .map_err(server_error)?;
        flow_changed |= changed;
    }
    if let Some(notes) = notes {
        if notes.len() != item_ids.len() {
            return Err(ServerFnError::new("Each song needs a note field"));
        }
        for (index, (song_id, body)) in item_ids.iter().zip(notes).enumerate() {
            crate::models::wishlist::set_medley_transition(
                &pool,
                medley_id,
                *song_id,
                item_ids.get(index + 1).copied(),
                &body,
                member.id,
                is_admin,
            )
            .await
            .map_err(server_error)?;
        }
        flow_changed = true;
    }
    if flow_changed {
        let current = crate::models::wishlist::medley_list_snapshot(&pool, medley_id)
            .await
            .map_err(server_error)?;
        flow_changed = current != previous;
    }
    crate::models::wishlist::record_medley_list_revision(
        &pool,
        medley_id,
        &previous,
        member.id,
        &member.name,
    )
    .await
    .map_err(server_error)?;
    if previous_ids != item_ids {
        note_event(
            &pool,
            &member,
            ProgramEntryRef::Medley(medley_id),
            "medley_songs",
            "",
        )
        .await;
    }
    if flow_changed {
        discussion::mark_open_in_progress(
            &pool,
            ProgramEntryRef::Medley(medley_id),
            member.id,
            &member.name,
        )
        .await;
    }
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
        member.role == MemberRole::Admin,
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
    let previous: String = sqlx::query_scalar("SELECT name FROM wishlist_medleys WHERE id = $1")
        .bind(medley_id)
        .fetch_optional(&pool)
        .await
        .map_err(server_error)?
        .ok_or_else(|| ServerFnError::new("Medley not found"))?;
    WishlistItem::update_medley_name(&pool, medley_id, &name)
        .await
        .map_err(server_error)?;
    let name = name.trim();
    if previous != name {
        note_event(
            &pool,
            &member,
            ProgramEntryRef::Medley(medley_id),
            "title",
            &format!("{previous}\n{name}"),
        )
        .await;
    }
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
    note_event(
        &pool,
        &member,
        ProgramEntryRef::Song(item_id),
        "program",
        "",
    )
    .await;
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
    note_event(
        &pool,
        &member,
        ProgramEntryRef::Medley(medley_id),
        "program",
        "",
    )
    .await;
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
    note_label_changes(
        &pool,
        &member,
        ProgramEntryRef::Medley(medley_id),
        &previous.labels,
        &assignment.labels,
    )
    .await;
    Ok(assignment)
}

#[server(WishlistCreateWithMetadata, "/api")]
pub(crate) async fn wishlist_create_with_metadata(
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
    WishlistItem::delete(&pool, item_id, member.id, member.role == MemberRole::Admin)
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
    let previous: Option<(Option<String>, Option<i32>, Option<String>)> =
        sqlx::query_as("SELECT link, tempo, musical_key FROM wishlist_items WHERE id = $1")
            .bind(item_id)
            .fetch_optional(&pool)
            .await
            .map_err(server_error)?;
    let Some((previous_link, previous_tempo, previous_key)) = previous else {
        return Err(ServerFnError::new("Song not found"));
    };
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
    let details = song_info_change_details(
        previous_link.as_deref(),
        previous_tempo,
        previous_key.as_deref(),
        &updated,
    );
    if !details.is_empty() {
        for detail in details {
            note_event(
                &pool,
                &member,
                ProgramEntryRef::Song(item_id),
                "song_info",
                &detail,
            )
            .await;
        }
    }
    Ok(updated)
}

#[cfg(feature = "ssr")]
fn song_info_change_details(
    previous_link: Option<&str>,
    previous_tempo: Option<i32>,
    previous_key: Option<&str>,
    updated: &WishlistItem,
) -> Vec<String> {
    let mut details = Vec::new();
    if previous_link != updated.link.as_deref() {
        details.push(format!(
            "link\n{}\n{}",
            previous_link.unwrap_or_default(),
            updated.link.as_deref().unwrap_or_default()
        ));
    }
    if previous_tempo != updated.tempo {
        details.push(format!(
            "tempo\n{}\n{}",
            previous_tempo
                .map(|value| value.to_string())
                .unwrap_or_default(),
            updated
                .tempo
                .map(|value| value.to_string())
                .unwrap_or_default()
        ));
    }
    if previous_key != updated.musical_key.as_deref() {
        details.push(format!(
            "key\n{}\n{}",
            previous_key.unwrap_or_default(),
            updated.musical_key.as_deref().unwrap_or_default()
        ));
    }
    details
}

#[server(WishlistUpdateSongTitle, "/api")]
pub(crate) async fn wishlist_update_song_title(
    item_id: uuid::Uuid,
    title: String,
    artist: String,
) -> Result<WishlistItem, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let previous: String = sqlx::query_scalar("SELECT title FROM wishlist_items WHERE id = $1")
        .bind(item_id)
        .fetch_optional(&pool)
        .await
        .map_err(server_error)?
        .ok_or_else(|| ServerFnError::new("Song not found"))?;
    let updated = WishlistItem::update_song_title(
        &pool,
        item_id,
        member.id,
        member.role == MemberRole::Admin,
        &title,
        Some(&artist),
    )
    .await
    .map_err(server_error)?;
    if previous != updated.title {
        note_event(
            &pool,
            &member,
            ProgramEntryRef::Song(item_id),
            "title",
            &format!("{previous}\n{}", updated.title),
        )
        .await;
    }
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
    note_label_changes(
        &pool,
        &member,
        ProgramEntryRef::Song(item_id),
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
