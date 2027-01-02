#[cfg(feature = "ssr")]
use crate::models::ProgramEntryRef;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
#[cfg(feature = "ssr")]
use sqlx::PgPool;
use uuid::Uuid;

pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_ATTACHMENTS_PER_COMMENT: usize = 5;
pub const MAX_COMMENT_CHARS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscussionAttachment {
    pub id: Uuid,
    pub file_name: String,
    pub content_type: String,
    pub size: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscussionComment {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub thread: bool,
    pub resolved: bool,
    pub author_id: Option<Uuid>,
    pub author_name: String,
    pub body: String,
    pub html: String,
    pub created_at: DateTime<Utc>,
    pub edited_at: Option<DateTime<Utc>>,
    pub deleted: bool,
    pub attachments: Vec<DiscussionAttachment>,
    pub revisions: Vec<crate::models::DescriptionRevision>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscussionEvent {
    pub id: Uuid,
    pub actor_name: String,
    pub kind: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct LabelChange {
    pub added: bool,
    pub name: String,
    pub color: String,
}

pub fn parse_label_changes(detail: &str) -> Vec<LabelChange> {
    let parts = detail.split('\n').collect::<Vec<_>>();
    if parts.len() < 3 || !parts.len().is_multiple_of(3) {
        return Vec::new();
    }
    let mut changes = Vec::new();
    for chunk in parts.chunks(3) {
        let added = match chunk[0] {
            "added" => true,
            "removed" => false,
            _ => return Vec::new(),
        };
        changes.push(LabelChange {
            added,
            name: chunk[1].to_string(),
            color: chunk[2].to_string(),
        });
    }
    changes
}

#[cfg(feature = "ssr")]
fn label_changes_detail(changes: &[LabelChange]) -> String {
    changes
        .iter()
        .map(|change| {
            format!(
                "{}\n{}\n{}",
                if change.added { "added" } else { "removed" },
                change.name,
                change.color
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscussionThread {
    pub comments: Vec<DiscussionComment>,
    pub events: Vec<DiscussionEvent>,
    pub mention_names: Vec<String>,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum DiscussionError {
    #[error("Comment must be 1-10000 characters")]
    InvalidBody,
    #[error("You can attach at most five files")]
    TooManyFiles,
    #[error("Each file must be 10 MB or smaller")]
    FileTooLarge,
    #[error("Only PDF and Word files are allowed")]
    InvalidFile,
    #[error("You do not have permission to change this comment")]
    Forbidden,
    #[error("Comment not found")]
    NotFound,
    #[error("This is not a thread")]
    NotAThread,
    #[error("Discussion target not found")]
    TargetNotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[cfg(feature = "ssr")]
pub struct IncomingFile {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[cfg(feature = "ssr")]
pub fn discussion_dir(target: ProgramEntryRef) -> std::path::PathBuf {
    let id = match target {
        ProgramEntryRef::Song(id) | ProgramEntryRef::Medley(id) => id,
    };
    std::path::PathBuf::from("uploads/discussion").join(id.to_string())
}

#[cfg(feature = "ssr")]
pub fn attachment_path(target: ProgramEntryRef, attachment_id: Uuid) -> std::path::PathBuf {
    discussion_dir(target).join(attachment_id.to_string())
}

#[cfg(feature = "ssr")]
pub fn validate_comment_body(body: &str) -> Result<String, DiscussionError> {
    let body = body.trim();
    if body.is_empty() || body.chars().count() > MAX_COMMENT_CHARS {
        return Err(DiscussionError::InvalidBody);
    }
    Ok(body.to_string())
}

#[cfg(feature = "ssr")]
pub fn validate_attachment(
    file_name: &str,
    bytes: &[u8],
) -> Result<(String, String), DiscussionError> {
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(DiscussionError::FileTooLarge);
    }
    let name = file_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(file_name)
        .trim();
    if name.is_empty() || name.chars().count() > 180 || name.chars().any(char::is_control) {
        return Err(DiscussionError::InvalidFile);
    }
    let lower = name.to_ascii_lowercase();
    let content_type = if lower.ends_with(".pdf") && bytes.starts_with(b"%PDF") {
        "application/pdf"
    } else if lower.ends_with(".docx") && bytes.starts_with(b"PK") {
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
    } else if lower.ends_with(".doc") && bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        "application/msword"
    } else {
        return Err(DiscussionError::InvalidFile);
    };
    Ok((name.to_string(), content_type.to_string()))
}

#[cfg(feature = "ssr")]
pub async fn load_thread(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<DiscussionThread, DiscussionError> {
    ensure_target(pool, target).await?;
    let mention_names = sqlx::query_scalar::<_, String>(
        "SELECT name FROM members WHERE active = TRUE ORDER BY char_length(name) DESC, name",
    )
    .fetch_all(pool)
    .await?;
    let comments = load_comments(pool, target).await?;
    let events = load_events(pool, target).await?;
    Ok(DiscussionThread {
        comments,
        events,
        mention_names,
    })
}

#[cfg(feature = "ssr")]
#[allow(clippy::too_many_arguments)]
pub async fn create_comment(
    pool: &PgPool,
    target: ProgramEntryRef,
    parent_id: Option<Uuid>,
    author_id: Uuid,
    author_name: &str,
    body: &str,
    files: &[IncomingFile],
    thread: bool,
) -> Result<Uuid, DiscussionError> {
    ensure_target(pool, target).await?;
    if files.len() > MAX_ATTACHMENTS_PER_COMMENT {
        return Err(DiscussionError::TooManyFiles);
    }
    let body = if body.trim().is_empty() && !files.is_empty() {
        String::new()
    } else {
        validate_comment_body(body)?
    };
    if let Some(parent_id) = parent_id {
        ensure_parent(pool, target, parent_id).await?;
    }
    let stored = validated_uploads(files)?;
    let attachment_ids: Vec<Uuid> = stored.iter().map(|(id, _, _)| *id).collect();

    let comment_id = Uuid::new_v4();
    write_files(target, &attachment_ids, files).await?;

    let saved = save_comment(
        pool,
        NewComment {
            id: comment_id,
            target,
            parent_id,
            thread: thread && parent_id.is_none(),
            author_id,
            author_name,
            body: &body,
        },
        &stored,
    )
    .await;
    if saved.is_err() {
        remove_files(target, &attachment_ids).await;
    }
    saved?;
    mark_open_in_progress(pool, target, author_id, author_name).await;
    Ok(comment_id)
}

/// Songs inside a medley record history on the medley.
#[cfg(feature = "ssr")]
async fn history_target(pool: &PgPool, target: ProgramEntryRef) -> Option<ProgramEntryRef> {
    let resolved = match target {
        ProgramEntryRef::Song(item_id) => match medley_id_for_song(pool, item_id).await {
            Ok(Some(medley_id)) => ProgramEntryRef::Medley(medley_id),
            Ok(None) => target,
            Err(error) => {
                tracing::warn!(%error, "Could not resolve discussion target");
                return None;
            }
        },
        ProgramEntryRef::Medley(_) => target,
    };
    Some(resolved)
}

/// Moves an open song or medley to in progress after work has started.
#[cfg(feature = "ssr")]
pub async fn mark_open_in_progress(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
) {
    let Some(target) = history_target(pool, target).await else {
        return;
    };
    let advanced = match target {
        ProgramEntryRef::Song(item_id) => {
            crate::models::WishlistItem::advance_open_song(pool, item_id).await
        }
        ProgramEntryRef::Medley(medley_id) => {
            crate::models::WishlistItem::advance_open_medley(pool, medley_id).await
        }
    };
    match advanced {
        Ok(true) => {
            record_change_event(
                pool,
                target,
                actor_id,
                actor_name,
                "status",
                "open",
                "in_progress",
            )
            .await;
        }
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "Could not move open work to in progress"),
    }
}

#[cfg(feature = "ssr")]
pub async fn edit_comment(
    pool: &PgPool,
    comment_id: Uuid,
    member_id: Uuid,
    body: &str,
) -> Result<(), DiscussionError> {
    let body = validate_comment_body(body)?;
    let current: Option<(Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT author_id, body, author_name FROM wishlist_comments WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(comment_id)
    .fetch_optional(pool)
    .await?;
    let Some((author_id, current_body, author_name)) = current else {
        return Err(DiscussionError::NotFound);
    };
    if author_id != Some(member_id) {
        return Err(DiscussionError::Forbidden);
    }
    if current_body == body {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO wishlist_comment_revisions (id, comment_id, actor_id, actor_name, body)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(comment_id)
    .bind(member_id)
    .bind(&author_name)
    .bind(&current_body)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE wishlist_comments
         SET body = $1, edited_at = NOW()
         WHERE id = $2 AND author_id = $3 AND deleted_at IS NULL",
    )
    .bind(&body)
    .bind(comment_id)
    .bind(member_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(feature = "ssr")]
pub async fn delete_comment(
    pool: &PgPool,
    comment_id: Uuid,
    member_id: Uuid,
) -> Result<(), DiscussionError> {
    let row: Option<(Option<Uuid>, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT wishlist_item_id, medley_id, author_id FROM wishlist_comments WHERE id = $1",
    )
    .bind(comment_id)
    .fetch_optional(pool)
    .await?;
    let Some((item_id, medley_id, author_id)) = row else {
        return Err(DiscussionError::NotFound);
    };
    if author_id != Some(member_id) {
        return Err(DiscussionError::Forbidden);
    }
    let target = target_from_ids(item_id, medley_id)?;
    let attachment_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM wishlist_attachments WHERE comment_id = $1")
            .bind(comment_id)
            .fetch_all(pool)
            .await?;
    sqlx::query("DELETE FROM wishlist_attachments WHERE comment_id = $1")
        .bind(comment_id)
        .execute(pool)
        .await?;
    sqlx::query(
        "UPDATE wishlist_comments SET body = '', deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(comment_id)
    .execute(pool)
    .await?;
    remove_files(target, &attachment_ids).await;
    Ok(())
}

#[cfg(feature = "ssr")]
pub async fn set_thread_resolved(
    pool: &PgPool,
    comment_id: Uuid,
    resolved: bool,
) -> Result<(), DiscussionError> {
    let updated = sqlx::query(
        "UPDATE wishlist_comments
         SET resolved = $1
         WHERE id = $2
           AND parent_id IS NULL
           AND (
                thread = TRUE
                OR EXISTS (
                    SELECT 1 FROM wishlist_comments AS reply
                    WHERE reply.parent_id = wishlist_comments.id
                )
           )",
    )
    .bind(resolved)
    .bind(comment_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_comments WHERE id = $1)")
                .bind(comment_id)
                .fetch_one(pool)
                .await?;
        return Err(if exists {
            DiscussionError::NotAThread
        } else {
            DiscussionError::NotFound
        });
    }
    Ok(())
}

#[cfg(feature = "ssr")]
pub async fn record_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
    kind: &str,
    detail: &str,
) {
    let Some(target) = history_target(pool, target).await else {
        return;
    };
    let (item_id, medley_id) = split_target(target);
    if let Err(error) = sqlx::query(
        "INSERT INTO wishlist_events
            (id, wishlist_item_id, medley_id, actor_id, actor_name, kind, detail)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::new_v4())
    .bind(item_id)
    .bind(medley_id)
    .bind(actor_id)
    .bind(actor_name)
    .bind(kind)
    .bind(detail)
    .execute(pool)
    .await
    {
        tracing::warn!(%error, "Could not store discussion event");
    }
}

/// Keeps only the newest change when the same person edits the same field again quickly.
#[cfg(feature = "ssr")]
pub async fn record_change_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
    kind: &str,
    previous: &str,
    next: &str,
) {
    if previous == next {
        return;
    }
    let Some((event_kind, detail)) = change_event_detail(kind, previous, next) else {
        return;
    };
    let Some(target) = history_target(pool, target).await else {
        return;
    };
    let merged = match replace_recent_change_event(pool, target, actor_id, kind, next).await {
        Ok(merged) => merged,
        Err(error) => {
            tracing::warn!(%error, "Could not check recent change events");
            false
        }
    };
    if merged {
        return;
    }
    record_event(pool, target, actor_id, actor_name, event_kind, &detail).await;
}

/// Groups a recent label burst and drops a quick opposite toggle.
#[cfg(feature = "ssr")]
pub async fn record_label_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
    change: &LabelChange,
) {
    let Some(target) = history_target(pool, target).await else {
        return;
    };
    let merged = match update_recent_label_event(pool, target, actor_id, change).await {
        Ok(merged) => merged,
        Err(error) => {
            tracing::warn!(%error, "Could not check recent label events");
            false
        }
    };
    if merged {
        return;
    }
    record_event(
        pool,
        target,
        actor_id,
        actor_name,
        "labels",
        &label_changes_detail(std::slice::from_ref(change)),
    )
    .await;
}

#[cfg(feature = "ssr")]
pub async fn target_for_comment(
    pool: &PgPool,
    comment_id: Uuid,
) -> Result<ProgramEntryRef, DiscussionError> {
    let row: Option<(Option<Uuid>, Option<Uuid>)> =
        sqlx::query_as("SELECT wishlist_item_id, medley_id FROM wishlist_comments WHERE id = $1")
            .bind(comment_id)
            .fetch_optional(pool)
            .await?;
    let Some((item_id, medley_id)) = row else {
        return Err(DiscussionError::NotFound);
    };
    target_from_ids(item_id, medley_id)
}

#[cfg(feature = "ssr")]
pub async fn medley_id_for_song(pool: &PgPool, item_id: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT medley_id FROM wishlist_medley_items WHERE wishlist_item_id = $1")
        .bind(item_id)
        .fetch_optional(pool)
        .await
}

/// True when the song or medley still has an unresolved thread.
#[cfg(feature = "ssr")]
pub async fn has_open_threads<'e, E>(
    executor: E,
    target: ProgramEntryRef,
) -> Result<bool, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let (item_id, medley_id) = match target {
        ProgramEntryRef::Song(id) => (Some(id), None),
        ProgramEntryRef::Medley(id) => (None, Some(id)),
    };
    sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM wishlist_comments
            WHERE parent_id IS NULL
              AND thread = TRUE
              AND resolved = FALSE
              AND wishlist_item_id IS NOT DISTINCT FROM $1
              AND medley_id IS NOT DISTINCT FROM $2
        )",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_one(executor)
    .await
}

#[cfg(feature = "ssr")]
pub async fn load_attachment(
    pool: &PgPool,
    attachment_id: Uuid,
) -> Result<(ProgramEntryRef, String, String), DiscussionError> {
    let row: Option<(Option<Uuid>, Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT comment.wishlist_item_id, comment.medley_id, attachment.file_name, attachment.content_type
         FROM wishlist_attachments AS attachment
         JOIN wishlist_comments AS comment ON comment.id = attachment.comment_id
         WHERE attachment.id = $1 AND comment.deleted_at IS NULL",
    )
    .bind(attachment_id)
    .fetch_optional(pool)
    .await?;
    let Some((item_id, medley_id, file_name, content_type)) = row else {
        return Err(DiscussionError::NotFound);
    };
    Ok((
        target_from_ids(item_id, medley_id)?,
        file_name,
        content_type,
    ))
}

/// Removes the discussion folder when the song or medley is gone.
#[cfg(feature = "ssr")]
pub async fn remove_target_files_if_gone(pool: &PgPool, target: ProgramEntryRef) {
    let exists = match target_exists(pool, target).await {
        Ok(exists) => exists,
        Err(error) => {
            tracing::warn!(%error, "Could not check discussion files");
            return;
        }
    };
    if exists {
        return;
    }
    if let Err(error) = tokio::fs::remove_dir_all(discussion_dir(target)).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "Could not remove discussion files");
    }
}

#[cfg(feature = "ssr")]
async fn update_recent_label_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    change: &LabelChange,
) -> Result<bool, sqlx::Error> {
    let Some(last) = latest_event(pool, target).await? else {
        return Ok(false);
    };
    let mut recent = parse_label_changes(&last.detail);
    if !is_recent_own_event(&last, actor_id, "labels") || recent.is_empty() {
        return Ok(false);
    }
    if let Some(index) = recent
        .iter()
        .rposition(|existing| existing.name == change.name && existing.added != change.added)
    {
        recent.remove(index);
    } else {
        recent.push(change.clone());
    }
    if recent.is_empty() {
        sqlx::query("DELETE FROM wishlist_events WHERE id = $1")
            .bind(last.id)
            .execute(pool)
            .await?;
        return Ok(true);
    }
    sqlx::query("UPDATE wishlist_events SET detail = $1, created_at = NOW() WHERE id = $2")
        .bind(label_changes_detail(&recent))
        .bind(last.id)
        .execute(pool)
        .await?;
    Ok(true)
}

#[cfg(feature = "ssr")]
fn is_recent_own_event(last: &LatestEvent, actor_id: Uuid, kind: &str) -> bool {
    last.kind == kind
        && last.actor_id == Some(actor_id)
        && Utc::now() - last.created_at <= chrono::Duration::minutes(5)
}

#[cfg(feature = "ssr")]
fn change_event_detail(kind: &str, from: &str, to: &str) -> Option<(&'static str, String)> {
    Some(match kind {
        "status" => ("status", format!("{from}\n{to}")),
        "title" => ("title", format!("{from}\n{to}")),
        "category" => ("category", format!("{from}\n{to}\n")),
        "key" | "tempo" | "link" => ("song_info", format!("{kind}\n{from}\n{to}")),
        _ => return None,
    })
}

#[cfg(feature = "ssr")]
fn change_burst_from<'a>(kind: &str, last_kind: &str, detail: &'a str) -> Option<&'a str> {
    match kind {
        "status" | "title" if last_kind == kind => detail.split_once('\n').map(|(from, _)| from),
        "category" if last_kind == "category" => detail
            .strip_suffix('\n')
            .and_then(|body| body.split_once('\n'))
            .map(|(from, _)| from),
        "key" | "tempo" | "link" if last_kind == "song_info" => detail
            .strip_prefix(kind)
            .and_then(|rest| rest.strip_prefix('\n'))
            .and_then(|rest| rest.split_once('\n'))
            .map(|(from, _)| from),
        _ => None,
    }
}

#[cfg(feature = "ssr")]
async fn replace_recent_change_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    kind: &str,
    next: &str,
) -> Result<bool, sqlx::Error> {
    let Some(last) = latest_event(pool, target).await? else {
        return Ok(false);
    };
    let event_kind = match kind {
        "key" | "tempo" | "link" => "song_info",
        "status" | "title" | "category" => kind,
        _ => return Ok(false),
    };
    if !is_recent_own_event(&last, actor_id, event_kind) {
        return Ok(false);
    }
    if kind == "status" && !last.detail.contains('\n') {
        sqlx::query("UPDATE wishlist_events SET detail = $1, created_at = NOW() WHERE id = $2")
            .bind(next)
            .bind(last.id)
            .execute(pool)
            .await?;
        return Ok(true);
    }
    let Some(burst_from) = change_burst_from(kind, &last.kind, &last.detail) else {
        return Ok(false);
    };
    if burst_from == next {
        sqlx::query("DELETE FROM wishlist_events WHERE id = $1")
            .bind(last.id)
            .execute(pool)
            .await?;
        return Ok(true);
    }
    let Some((_, detail)) = change_event_detail(kind, burst_from, next) else {
        return Ok(false);
    };
    sqlx::query("UPDATE wishlist_events SET detail = $1, created_at = NOW() WHERE id = $2")
        .bind(detail)
        .bind(last.id)
        .execute(pool)
        .await?;
    Ok(true)
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct LatestEvent {
    id: Uuid,
    actor_id: Option<Uuid>,
    kind: String,
    detail: String,
    created_at: DateTime<Utc>,
}

#[cfg(feature = "ssr")]
async fn latest_event(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<Option<LatestEvent>, sqlx::Error> {
    let (item_id, medley_id) = split_target(target);
    sqlx::query_as(
        "SELECT id, actor_id, kind, detail, created_at
         FROM wishlist_events
         WHERE wishlist_item_id IS NOT DISTINCT FROM $1
           AND medley_id IS NOT DISTINCT FROM $2
         ORDER BY created_at DESC, id DESC
         LIMIT 1",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_optional(pool)
    .await
}

#[cfg(feature = "ssr")]
struct NewComment<'a> {
    id: Uuid,
    target: ProgramEntryRef,
    parent_id: Option<Uuid>,
    thread: bool,
    author_id: Uuid,
    author_name: &'a str,
    body: &'a str,
}

#[cfg(feature = "ssr")]
async fn save_comment(
    pool: &PgPool,
    comment: NewComment<'_>,
    stored: &[(Uuid, (String, String), &IncomingFile)],
) -> Result<(), DiscussionError> {
    let (item_id, medley_id) = split_target(comment.target);
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO wishlist_comments
            (id, wishlist_item_id, medley_id, parent_id, thread, author_id, author_name, body)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(comment.id)
    .bind(item_id)
    .bind(medley_id)
    .bind(comment.parent_id)
    .bind(comment.thread)
    .bind(comment.author_id)
    .bind(comment.author_name)
    .bind(comment.body)
    .execute(&mut *transaction)
    .await?;
    if let Some(parent_id) = comment.parent_id {
        sqlx::query("UPDATE wishlist_comments SET thread = TRUE, resolved = FALSE WHERE id = $1")
            .bind(parent_id)
            .execute(&mut *transaction)
            .await?;
    }
    for (id, (file_name, content_type), file) in stored {
        sqlx::query(
            "INSERT INTO wishlist_attachments (id, comment_id, file_name, content_type, size)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(comment.id)
        .bind(file_name)
        .bind(content_type)
        .bind(file.bytes.len() as i32)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(feature = "ssr")]
type ValidatedUpload<'a> = (Uuid, (String, String), &'a IncomingFile);

#[cfg(feature = "ssr")]
pub(crate) fn validated_uploads(
    files: &[IncomingFile],
) -> Result<Vec<ValidatedUpload<'_>>, DiscussionError> {
    files
        .iter()
        .map(|file| {
            Ok((
                Uuid::new_v4(),
                validate_attachment(&file.file_name, &file.bytes)?,
                file,
            ))
        })
        .collect()
}

#[cfg(feature = "ssr")]
pub(crate) async fn write_files(
    target: ProgramEntryRef,
    attachment_ids: &[Uuid],
    files: &[IncomingFile],
) -> Result<(), DiscussionError> {
    if files.is_empty() {
        return Ok(());
    }
    let written = async {
        tokio::fs::create_dir_all(discussion_dir(target))
            .await
            .map_err(|error| DiscussionError::Database(sqlx::Error::Io(error)))?;
        for (attachment_id, file) in attachment_ids.iter().zip(files) {
            tokio::fs::write(attachment_path(target, *attachment_id), &file.bytes)
                .await
                .map_err(|error| DiscussionError::Database(sqlx::Error::Io(error)))?;
        }
        Ok::<(), DiscussionError>(())
    }
    .await;
    if written.is_err() {
        remove_files(target, attachment_ids).await;
    }
    written
}

#[cfg(feature = "ssr")]
pub(crate) async fn remove_files(target: ProgramEntryRef, attachment_ids: &[Uuid]) {
    for attachment_id in attachment_ids {
        if let Err(error) = tokio::fs::remove_file(attachment_path(target, *attachment_id)).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "Could not remove discussion file");
        }
    }
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct CommentRow {
    id: Uuid,
    parent_id: Option<Uuid>,
    author_id: Option<Uuid>,
    author_name: String,
    body: String,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
    thread: bool,
    resolved: bool,
}

#[cfg(feature = "ssr")]
async fn load_comments(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<Vec<DiscussionComment>, DiscussionError> {
    let (item_id, medley_id) = split_target(target);
    let rows = sqlx::query_as::<_, CommentRow>(
        "SELECT id, parent_id, author_id, author_name, body, created_at, edited_at, deleted_at, thread, resolved
         FROM wishlist_comments
         WHERE wishlist_item_id IS NOT DISTINCT FROM $1
           AND medley_id IS NOT DISTINCT FROM $2
         ORDER BY created_at, id",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_all(pool)
    .await?;
    let attachments = sqlx::query_as::<_, (Uuid, Uuid, String, String, i32)>(
        "SELECT attachment.comment_id, attachment.id, attachment.file_name, attachment.content_type, attachment.size
         FROM wishlist_attachments AS attachment
         JOIN wishlist_comments AS comment ON comment.id = attachment.comment_id
         WHERE comment.wishlist_item_id IS NOT DISTINCT FROM $1
           AND comment.medley_id IS NOT DISTINCT FROM $2
         ORDER BY attachment.file_name, attachment.id",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_all(pool)
    .await?;
    let revisions = sqlx::query_as::<_, (Uuid, Uuid, String, String, DateTime<Utc>)>(
        "SELECT revision.comment_id, revision.id, revision.actor_name, revision.body, revision.created_at
         FROM wishlist_comment_revisions AS revision
         JOIN wishlist_comments AS comment ON comment.id = revision.comment_id
         WHERE comment.wishlist_item_id IS NOT DISTINCT FROM $1
           AND comment.medley_id IS NOT DISTINCT FROM $2
         ORDER BY revision.created_at DESC, revision.id DESC",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_all(pool)
    .await?;

    let parents_with_replies: std::collections::HashSet<Uuid> = rows
        .iter()
        .filter(|row| row.deleted_at.is_none())
        .filter_map(|row| row.parent_id)
        .collect();
    let mut comments = Vec::new();
    for row in rows {
        let deleted = row.deleted_at.is_some();
        if deleted && (row.parent_id.is_some() || !parents_with_replies.contains(&row.id)) {
            continue;
        }
        comments.push(DiscussionComment {
            id: row.id,
            parent_id: row.parent_id,
            thread: row.thread || parents_with_replies.contains(&row.id),
            resolved: row.resolved,
            author_id: row.author_id,
            author_name: row.author_name,
            html: String::new(),
            body: row.body,
            created_at: row.created_at,
            edited_at: row.edited_at,
            deleted,
            attachments: attachments
                .iter()
                .filter(|(comment_id, ..)| *comment_id == row.id)
                .map(
                    |(_, attachment_id, file_name, content_type, size)| DiscussionAttachment {
                        id: *attachment_id,
                        file_name: file_name.clone(),
                        content_type: content_type.clone(),
                        size: *size,
                    },
                )
                .collect(),
            revisions: revisions
                .iter()
                .filter(|(comment_id, ..)| *comment_id == row.id)
                .map(
                    |(_, id, actor_name, body, created_at)| crate::models::DescriptionRevision {
                        id: *id,
                        actor_name: actor_name.clone(),
                        body: body.clone(),
                        created_at: *created_at,
                    },
                )
                .collect(),
        });
    }
    Ok(comments)
}

#[cfg(feature = "ssr")]
async fn load_events(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<Vec<DiscussionEvent>, DiscussionError> {
    let (item_id, medley_id) = split_target(target);
    let rows = sqlx::query_as::<_, (Uuid, String, String, String, DateTime<Utc>)>(
        "SELECT id, actor_name, kind, detail, created_at
         FROM wishlist_events
         WHERE wishlist_item_id IS NOT DISTINCT FROM $1
           AND medley_id IS NOT DISTINCT FROM $2
           AND kind <> 'description'
         ORDER BY created_at, id",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, actor_name, kind, detail, created_at)| DiscussionEvent {
                id,
                actor_name,
                kind,
                detail,
                created_at,
            },
        )
        .collect())
}

#[cfg(feature = "ssr")]
pub(crate) async fn ensure_target(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<(), DiscussionError> {
    if target_exists(pool, target).await? {
        Ok(())
    } else {
        Err(DiscussionError::TargetNotFound)
    }
}

#[cfg(feature = "ssr")]
async fn target_exists(pool: &PgPool, target: ProgramEntryRef) -> Result<bool, sqlx::Error> {
    match target {
        ProgramEntryRef::Song(id) => {
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_items WHERE id = $1)")
                .bind(id)
                .fetch_one(pool)
                .await
        }
        ProgramEntryRef::Medley(id) => {
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_medleys WHERE id = $1)")
                .bind(id)
                .fetch_one(pool)
                .await
        }
    }
}

#[cfg(feature = "ssr")]
async fn ensure_parent(
    pool: &PgPool,
    target: ProgramEntryRef,
    parent_id: Uuid,
) -> Result<(), DiscussionError> {
    let (item_id, medley_id) = split_target(target);
    let parent: Option<(Option<Uuid>, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT parent_id, wishlist_item_id, medley_id FROM wishlist_comments WHERE id = $1",
    )
    .bind(parent_id)
    .fetch_optional(pool)
    .await?;
    match parent {
        Some((None, parent_item, parent_medley))
            if parent_item == item_id && parent_medley == medley_id =>
        {
            Ok(())
        }
        Some(_) => Err(DiscussionError::Forbidden),
        None => Err(DiscussionError::NotFound),
    }
}

#[cfg(feature = "ssr")]
pub(crate) fn split_target(target: ProgramEntryRef) -> (Option<Uuid>, Option<Uuid>) {
    match target {
        ProgramEntryRef::Song(id) => (Some(id), None),
        ProgramEntryRef::Medley(id) => (None, Some(id)),
    }
}

#[cfg(feature = "ssr")]
pub(crate) fn target_from_ids(
    item_id: Option<Uuid>,
    medley_id: Option<Uuid>,
) -> Result<ProgramEntryRef, DiscussionError> {
    match (item_id, medley_id) {
        (Some(id), None) => Ok(ProgramEntryRef::Song(id)),
        (None, Some(id)) => Ok(ProgramEntryRef::Medley(id)),
        _ => Err(DiscussionError::NotFound),
    }
}

#[cfg(test)]
mod parse_tests {
    use super::parse_label_changes;

    #[test]
    fn reads_one_or_more_label_changes() {
        let changes = parse_label_changes("added\nParty\n#111111\nremoved\nBallad\n#222222");
        assert_eq!(changes.len(), 2);
        assert!(changes[0].added);
        assert_eq!(changes[1].name, "Ballad");
    }
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::plan::{self, PlanSection};
    use crate::models::program;
    use crate::models::{Member, MemberRole, WishlistCategory, WishlistItem};

    async fn admin(pool: &PgPool) -> Member {
        Member::find_active_by_name(pool, "Admin")
            .await
            .unwrap()
            .expect("migration seeds an admin")
    }

    async fn member(pool: &PgPool, name: &str) -> Member {
        Member::create(pool, name, MemberRole::Member)
            .await
            .unwrap()
    }

    async fn song(pool: &PgPool, title: &str, owner: &Member) -> WishlistItem {
        WishlistItem::create(
            pool,
            title,
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            owner.id,
            &owner.name,
        )
        .await
        .unwrap()
    }

    fn pdf_file(name: &str) -> IncomingFile {
        IncomingFile {
            file_name: name.into(),
            bytes: b"%PDF-1.4 test".to_vec(),
        }
    }

    async fn open_threads(pool: &PgPool, target: ProgramEntryRef) -> bool {
        load_thread(pool, target)
            .await
            .unwrap()
            .comments
            .iter()
            .any(|comment| comment.parent_id.is_none() && comment.thread && !comment.resolved)
    }

    async fn comment_with_file(
        pool: &PgPool,
        target: ProgramEntryRef,
        author: &Member,
        name: &str,
    ) -> (Uuid, Uuid) {
        let comment_id = create_comment(
            pool,
            target,
            None,
            author.id,
            &author.name,
            "See file",
            &[pdf_file(name)],
            false,
        )
        .await
        .unwrap();
        let thread = load_thread(pool, target).await.unwrap();
        let attachment_id = thread
            .comments
            .iter()
            .find(|comment| comment.id == comment_id)
            .unwrap()
            .attachments[0]
            .id;
        (comment_id, attachment_id)
    }

    fn file_exists(target: ProgramEntryRef, attachment_id: Uuid) -> bool {
        attachment_path(target, attachment_id).exists()
    }

    #[test]
    fn rejects_invalid_uploads() {
        assert!(matches!(
            validate_attachment("notes.txt", b"hello"),
            Err(DiscussionError::InvalidFile)
        ));
        assert!(matches!(
            validate_attachment("score.pdf", b"not a pdf"),
            Err(DiscussionError::InvalidFile)
        ));
        assert!(matches!(
            validate_attachment("score.pdf", &vec![b'a'; MAX_ATTACHMENT_BYTES + 1]),
            Err(DiscussionError::FileTooLarge)
        ));
        assert!(validate_attachment("score.pdf", b"%PDF-1.4").is_ok());
        assert!(validate_attachment("score.docx", b"PK\x03\x04").is_ok());
        assert!(validate_attachment("score.doc", &[0xD0, 0xCF, 0x11, 0xE0, 0x00]).is_ok());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn comments_replies_and_permissions(pool: PgPool) {
        let admin = admin(&pool).await;
        let author = member(&pool, "Author").await;
        let other = member(&pool, "Other").await;
        let item = song(&pool, "Discussion song", &author).await;
        let target = ProgramEntryRef::Song(item.id);

        let parent = create_comment(
            &pool,
            target,
            None,
            author.id,
            &author.name,
            "Main comment",
            &[],
            false,
        )
        .await
        .unwrap();
        let started = create_comment(
            &pool,
            target,
            None,
            author.id,
            &author.name,
            "Please check this",
            &[],
            true,
        )
        .await
        .unwrap();
        let thread = load_thread(&pool, target).await.unwrap();
        assert!(
            thread
                .comments
                .iter()
                .find(|comment| comment.id == parent)
                .unwrap()
                .edited_at
                .is_none()
        );
        assert!(
            !thread
                .comments
                .iter()
                .find(|comment| comment.id == parent)
                .unwrap()
                .thread
        );
        assert!(
            thread
                .comments
                .iter()
                .find(|comment| comment.id == started)
                .unwrap()
                .thread
        );
        let reply = create_comment(
            &pool,
            target,
            Some(parent),
            other.id,
            &other.name,
            "A reply",
            &[],
            false,
        )
        .await
        .unwrap();
        let thread = load_thread(&pool, target).await.unwrap();
        assert!(
            thread
                .comments
                .iter()
                .find(|comment| comment.id == parent)
                .unwrap()
                .thread
        );
        assert!(matches!(
            create_comment(
                &pool,
                target,
                Some(reply),
                author.id,
                &author.name,
                "Nested",
                &[],
                false,
            )
            .await,
            Err(DiscussionError::Forbidden)
        ));

        assert!(matches!(
            edit_comment(&pool, parent, other.id, "Nope").await,
            Err(DiscussionError::Forbidden)
        ));
        assert!(matches!(
            edit_comment(&pool, parent, admin.id, "Nope").await,
            Err(DiscussionError::Forbidden)
        ));
        edit_comment(&pool, parent, author.id, "Edited")
            .await
            .unwrap();
        let edited_at = load_thread(&pool, target)
            .await
            .unwrap()
            .comments
            .iter()
            .find(|comment| comment.id == parent)
            .unwrap()
            .edited_at;
        assert!(edited_at.is_some());
        assert_eq!(
            load_thread(&pool, target)
                .await
                .unwrap()
                .comments
                .iter()
                .find(|comment| comment.id == parent)
                .unwrap()
                .revisions
                .iter()
                .map(|revision| revision.body.as_str())
                .collect::<Vec<_>>(),
            ["Main comment"]
        );
        edit_comment(&pool, parent, author.id, "Edited")
            .await
            .unwrap();
        assert_eq!(
            load_thread(&pool, target)
                .await
                .unwrap()
                .comments
                .iter()
                .find(|comment| comment.id == parent)
                .unwrap()
                .edited_at,
            edited_at
        );
        assert!(matches!(
            delete_comment(&pool, parent, other.id).await,
            Err(DiscussionError::Forbidden)
        ));
        assert!(matches!(
            delete_comment(&pool, parent, admin.id).await,
            Err(DiscussionError::Forbidden)
        ));

        delete_comment(&pool, parent, author.id).await.unwrap();
        let thread = load_thread(&pool, target).await.unwrap();
        let deleted = thread
            .comments
            .iter()
            .find(|comment| comment.id == parent)
            .unwrap();
        assert!(deleted.deleted);
        assert!(thread.comments.iter().any(|comment| comment.id == reply));

        delete_comment(&pool, reply, other.id).await.unwrap();
        delete_comment(&pool, started, author.id).await.unwrap();
        let thread = load_thread(&pool, target).await.unwrap();
        assert!(thread.comments.is_empty());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn threads_can_be_resolved_and_reopened_by_reply(pool: PgPool) {
        let author = member(&pool, "Resolver").await;
        let item = song(&pool, "Resolve song", &author).await;
        let target = ProgramEntryRef::Song(item.id);
        let comment = create_comment(
            &pool,
            target,
            None,
            author.id,
            &author.name,
            "Just a comment",
            &[],
            false,
        )
        .await
        .unwrap();
        assert!(matches!(
            set_thread_resolved(&pool, comment, true).await,
            Err(DiscussionError::NotAThread)
        ));
        assert!(!open_threads(&pool, target).await);

        let thread_id = create_comment(
            &pool,
            target,
            None,
            author.id,
            &author.name,
            "Please check this",
            &[],
            true,
        )
        .await
        .unwrap();
        assert!(open_threads(&pool, target).await);
        set_thread_resolved(&pool, thread_id, true).await.unwrap();
        assert!(!open_threads(&pool, target).await);
        assert!(
            load_thread(&pool, target)
                .await
                .unwrap()
                .comments
                .iter()
                .find(|entry| entry.id == thread_id)
                .unwrap()
                .resolved
        );
        create_comment(
            &pool,
            target,
            Some(thread_id),
            author.id,
            &author.name,
            "Reopened by reply",
            &[],
            false,
        )
        .await
        .unwrap();
        assert!(open_threads(&pool, target).await);
        assert!(
            !load_thread(&pool, target)
                .await
                .unwrap()
                .comments
                .iter()
                .find(|entry| entry.id == thread_id)
                .unwrap()
                .resolved
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn too_many_files_are_rejected(pool: PgPool) {
        let admin = admin(&pool).await;
        let item = song(&pool, "Many files", &admin).await;
        let files: Vec<_> = (0..6)
            .map(|index| pdf_file(&format!("{index}.pdf")))
            .collect();
        assert!(matches!(
            create_comment(
                &pool,
                ProgramEntryRef::Song(item.id),
                None,
                admin.id,
                &admin.name,
                "Too many",
                &files,
                false,
            )
            .await,
            Err(DiscussionError::TooManyFiles)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn files_follow_comment_song_and_program_lifecycle(pool: PgPool) {
        let admin = admin(&pool).await;
        let item = song(&pool, "File song", &admin).await;
        let target = ProgramEntryRef::Song(item.id);
        let (comment_id, attachment_id) =
            comment_with_file(&pool, target, &admin, "score.pdf").await;
        assert!(file_exists(target, attachment_id));

        delete_comment(&pool, comment_id, admin.id).await.unwrap();
        assert!(!file_exists(target, attachment_id));

        let (_, attachment_id) = comment_with_file(&pool, target, &admin, "keep.pdf").await;
        program::move_song(&pool, item.id).await.unwrap();
        assert!(file_exists(target, attachment_id));
        assert_eq!(load_thread(&pool, target).await.unwrap().comments.len(), 1);

        WishlistItem::delete(&pool, item.id, admin.id, true)
            .await
            .unwrap();
        assert!(!file_exists(target, attachment_id));
        assert!(matches!(
            load_thread(&pool, target).await,
            Err(DiscussionError::TargetNotFound)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn medley_and_plan_deletes_remove_files(pool: PgPool) {
        let admin = admin(&pool).await;
        let first = song(&pool, "Medley one", &admin).await;
        let second = song(&pool, "Medley two", &admin).await;
        let medley_id =
            WishlistItem::create_medley(&pool, &[first.id, second.id], "Pair", admin.id)
                .await
                .unwrap();
        let medley = ProgramEntryRef::Medley(medley_id);
        let (_, medley_file) = comment_with_file(&pool, medley, &admin, "medley.pdf").await;
        WishlistItem::disband_medley(&pool, medley_id, admin.id, true)
            .await
            .unwrap();
        assert!(!file_exists(medley, medley_file));

        let third = song(&pool, "Auto one", &admin).await;
        let fourth = song(&pool, "Auto two", &admin).await;
        let auto_id = WishlistItem::create_medley(&pool, &[third.id, fourth.id], "Auto", admin.id)
            .await
            .unwrap();
        let auto = ProgramEntryRef::Medley(auto_id);
        let (_, auto_file) = comment_with_file(&pool, auto, &admin, "auto.pdf").await;
        WishlistItem::delete(&pool, third.id, admin.id, true)
            .await
            .unwrap();
        assert!(!file_exists(auto, auto_file));

        let planned = song(&pool, "Plan song", &admin).await;
        let planned_target = ProgramEntryRef::Song(planned.id);
        let (_, planned_file) = comment_with_file(&pool, planned_target, &admin, "plan.pdf").await;
        let entry = plan::add_entry(&pool, planned_target, PlanSection::Preparing)
            .await
            .unwrap();
        plan::remove_entry(&pool, entry.id).await.unwrap();
        assert!(file_exists(planned_target, planned_file));

        let special = plan::add_special(
            &pool,
            "Plan only",
            None,
            None,
            PlanSection::Preparing,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        let ProgramEntryRef::Song(special_id) = special.kind else {
            panic!("special wish should be a song");
        };
        let special_target = ProgramEntryRef::Song(special_id);
        let (_, special_file) =
            comment_with_file(&pool, special_target, &admin, "special.pdf").await;
        plan::dispose_plan_item(&pool, special_id, true)
            .await
            .unwrap();
        assert!(!file_exists(special_target, special_file));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn quick_label_toggle_does_not_stay_in_history(pool: PgPool) {
        let author = member(&pool, "Labeler").await;
        let item = song(&pool, "Label song", &author).await;
        let target = ProgramEntryRef::Song(item.id);
        let party_added = LabelChange {
            added: true,
            name: "Party".into(),
            color: "#0e7c66".into(),
        };
        let party_removed = LabelChange {
            added: false,
            name: "Party".into(),
            color: "#0e7c66".into(),
        };
        record_label_event(&pool, target, author.id, &author.name, &party_added).await;
        assert_eq!(load_thread(&pool, target).await.unwrap().events.len(), 1);

        record_label_event(&pool, target, author.id, &author.name, &party_removed).await;
        assert!(load_thread(&pool, target).await.unwrap().events.is_empty());

        record_label_event(&pool, target, author.id, &author.name, &party_added).await;
        record_label_event(
            &pool,
            target,
            author.id,
            &author.name,
            &LabelChange {
                added: true,
                name: "Ballad".into(),
                color: "#0969da".into(),
            },
        )
        .await;
        record_label_event(&pool, target, author.id, &author.name, &party_removed).await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].detail, "added\nBallad\n#0969da");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn first_comment_moves_open_song_to_in_progress(pool: PgPool) {
        let author = member(&pool, "Comment starter").await;
        let item = song(&pool, "Comment status song", &author).await;
        create_comment(
            &pool,
            ProgramEntryRef::Song(item.id),
            None,
            author.id,
            &author.name,
            "Let's try this",
            &[],
            false,
        )
        .await
        .unwrap();
        let listed = WishlistItem::list_all(&pool)
            .await
            .unwrap()
            .into_iter()
            .find(|song| song.id == item.id)
            .unwrap();
        assert_eq!(listed.status, crate::models::WishlistStatus::InProgress);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn quick_status_changes_keep_only_the_newest(pool: PgPool) {
        let author = member(&pool, "Status editor").await;
        let item = song(&pool, "Status history song", &author).await;
        let target = ProgramEntryRef::Song(item.id);
        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "status",
            "open",
            "in_progress",
        )
        .await;
        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "status",
            "in_progress",
            "ready",
        )
        .await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].detail, "open\nready");

        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "status",
            "ready",
            "open",
        )
        .await;
        assert!(load_thread(&pool, target).await.unwrap().events.is_empty());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn quick_field_changes_keep_only_the_newest(pool: PgPool) {
        let author = member(&pool, "Field editor").await;
        let other = member(&pool, "Other field editor").await;
        let item = song(&pool, "Field history song", &author).await;
        let target = ProgramEntryRef::Song(item.id);

        record_change_event(&pool, target, author.id, &author.name, "key", "", "C").await;
        record_change_event(&pool, target, author.id, &author.name, "key", "C", "G").await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].detail, "key\n\nG");

        record_change_event(&pool, target, author.id, &author.name, "key", "G", "Gm").await;
        record_change_event(&pool, target, author.id, &author.name, "key", "Gm", "").await;
        assert!(load_thread(&pool, target).await.unwrap().events.is_empty());

        record_change_event(&pool, target, author.id, &author.name, "tempo", "", "120").await;
        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "tempo",
            "120",
            "128",
        )
        .await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events[0].detail, "tempo\n\n128");

        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "link",
            "",
            "https://a.example",
        )
        .await;
        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "link",
            "https://a.example",
            "https://b.example",
        )
        .await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].detail, "link\n\nhttps://b.example");

        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "title",
            "Old",
            "New",
        )
        .await;
        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "title",
            "New",
            "Newest",
        )
        .await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events.len(), 3);
        assert_eq!(events[2].detail, "Old\nNewest");

        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "category",
            "",
            "Party",
        )
        .await;
        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "category",
            "Party",
            "Ballad",
        )
        .await;
        let events = load_thread(&pool, target).await.unwrap().events;
        assert_eq!(events.len(), 4);
        assert_eq!(events[3].detail, "\nBallad\n");

        record_change_event(
            &pool,
            target,
            author.id,
            &author.name,
            "category",
            "Ballad",
            "",
        )
        .await;
        assert_eq!(load_thread(&pool, target).await.unwrap().events.len(), 3);

        record_change_event(&pool, target, author.id, &author.name, "key", "C", "G").await;
        record_change_event(&pool, target, other.id, &other.name, "key", "G", "D").await;
        assert_eq!(load_thread(&pool, target).await.unwrap().events.len(), 5);

        sqlx::query(
            "UPDATE wishlist_events SET created_at = NOW() - INTERVAL '6 minutes' WHERE detail LIKE 'key%'",
        )
        .execute(&pool)
        .await
        .unwrap();
        record_change_event(&pool, target, author.id, &author.name, "key", "D", "E").await;
        assert_eq!(load_thread(&pool, target).await.unwrap().events.len(), 6);
    }
}
