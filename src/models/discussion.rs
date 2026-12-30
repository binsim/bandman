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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscussionEvent {
    pub id: Uuid,
    pub actor_name: String,
    pub kind: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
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
    std::path::PathBuf::from("uploads/discussion").join(target_id(target).to_string())
}

#[cfg(feature = "ssr")]
pub fn attachment_path(target: ProgramEntryRef, attachment_id: Uuid) -> std::path::PathBuf {
    discussion_dir(target).join(attachment_id.to_string())
}

#[cfg(feature = "ssr")]
fn target_id(target: ProgramEntryRef) -> Uuid {
    match target {
        ProgramEntryRef::Song(id) | ProgramEntryRef::Medley(id) => id,
    }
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
    let mut stored = Vec::new();
    for file in files {
        stored.push(validate_attachment(&file.file_name, &file.bytes)?);
    }

    let comment_id = Uuid::new_v4();
    let attachment_ids: Vec<Uuid> = files.iter().map(|_| Uuid::new_v4()).collect();
    if let Err(error) = write_files(target, &attachment_ids, files).await {
        remove_files(target, &attachment_ids).await;
        return Err(error);
    }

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
        &attachment_ids,
        &stored,
        files,
    )
    .await;
    if saved.is_err() {
        remove_files(target, &attachment_ids).await;
    }
    saved?;
    mark_open_in_progress(pool, target, author_id, author_name).await;
    Ok(comment_id)
}

/// Moves an open song or medley to in progress after work has started.
#[cfg(feature = "ssr")]
pub async fn mark_open_in_progress(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
) {
    let advanced = match target {
        ProgramEntryRef::Song(item_id) => {
            crate::models::WishlistItem::advance_open_song(pool, item_id).await
        }
        ProgramEntryRef::Medley(medley_id) => {
            crate::models::WishlistItem::advance_open_medley(pool, medley_id).await
        }
    }
    .unwrap_or(false);
    if advanced {
        record_status_event(pool, target, actor_id, actor_name, "open", "in_progress").await;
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
    let updated = sqlx::query(
        "UPDATE wishlist_comments
         SET body = $1, edited_at = NOW()
         WHERE id = $2 AND author_id = $3 AND deleted_at IS NULL",
    )
    .bind(&body)
    .bind(comment_id)
    .bind(member_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        return comment_write_error(pool, comment_id).await;
    }
    Ok(())
}

#[cfg(feature = "ssr")]
pub async fn delete_comment(
    pool: &PgPool,
    comment_id: Uuid,
    member_id: Uuid,
    is_admin: bool,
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
    if !(is_admin || author_id == Some(member_id)) {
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
pub async fn has_open_threads(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<bool, DiscussionError> {
    let (item_id, medley_id) = split_target(target);
    sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1
            FROM wishlist_comments AS comment
            WHERE comment.wishlist_item_id IS NOT DISTINCT FROM $1
              AND comment.medley_id IS NOT DISTINCT FROM $2
              AND comment.parent_id IS NULL
              AND comment.resolved = FALSE
              AND (
                    comment.thread = TRUE
                    OR EXISTS (
                        SELECT 1 FROM wishlist_comments AS reply
                        WHERE reply.parent_id = comment.id
                    )
              )
              AND (
                    comment.deleted_at IS NULL
                    OR EXISTS (
                        SELECT 1 FROM wishlist_comments AS reply
                        WHERE reply.parent_id = comment.id
                          AND reply.deleted_at IS NULL
                    )
              )
         )",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_one(pool)
    .await
    .map_err(Into::into)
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
    if let Err(error) = insert_event(pool, target, actor_id, actor_name, kind, detail).await {
        tracing::warn!(%error, "Could not store discussion event");
    }
}

/// Keeps only the newest status change when the same person edits it again quickly.
#[cfg(feature = "ssr")]
pub async fn record_status_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
    previous: &str,
    next: &str,
) {
    if previous == next {
        return;
    }
    match replace_recent_status_event(pool, target, actor_id, next).await {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "Could not check recent status events"),
    }
    record_event(
        pool,
        target,
        actor_id,
        actor_name,
        "status",
        &format!("{previous}\n{next}"),
    )
    .await;
}

/// Groups a recent label burst and drops a quick opposite toggle.
#[cfg(feature = "ssr")]
pub async fn record_label_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
    detail: &str,
) {
    match update_recent_label_event(pool, target, actor_id, detail).await {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "Could not check recent label events"),
    }
    record_event(pool, target, actor_id, actor_name, "labels", detail).await;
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
pub async fn target_for_song(
    pool: &PgPool,
    item_id: Uuid,
) -> Result<ProgramEntryRef, DiscussionError> {
    let medley_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT medley_id FROM wishlist_medley_items WHERE wishlist_item_id = $1",
    )
    .bind(item_id)
    .fetch_optional(pool)
    .await?;
    Ok(match medley_id {
        Some(medley_id) => ProgramEntryRef::Medley(medley_id),
        None => ProgramEntryRef::Song(item_id),
    })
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
    detail: &str,
) -> Result<bool, sqlx::Error> {
    let Some(change) = parse_label_change(detail) else {
        return Ok(false);
    };
    let change_name = change.1.clone();
    let (item_id, medley_id) = split_target(target);
    let last: Option<(Uuid, Option<Uuid>, String, String, DateTime<Utc>)> = sqlx::query_as(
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
    .await?;
    let Some((id, last_actor, kind, last_detail, created_at)) = last else {
        return Ok(false);
    };
    let mut changes = parse_label_changes(&last_detail);
    if kind != "labels"
        || last_actor != Some(actor_id)
        || changes.is_empty()
        || Utc::now() - created_at > chrono::Duration::minutes(5)
    {
        return Ok(false);
    }
    if let Some(index) = changes
        .iter()
        .rposition(|existing| existing.1 == change_name && existing.0 != change.0)
    {
        changes.remove(index);
    } else {
        changes.push(change);
    }
    if changes.is_empty() {
        sqlx::query("DELETE FROM wishlist_events WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await?;
        return Ok(true);
    }
    sqlx::query("UPDATE wishlist_events SET detail = $1, created_at = NOW() WHERE id = $2")
        .bind(label_changes_detail(&changes))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(true)
}

#[cfg(feature = "ssr")]
async fn replace_recent_status_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    next: &str,
) -> Result<bool, sqlx::Error> {
    let (item_id, medley_id) = split_target(target);
    let last: Option<(Uuid, Option<Uuid>, String, String, DateTime<Utc>)> = sqlx::query_as(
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
    .await?;
    let Some((id, last_actor, kind, last_detail, created_at)) = last else {
        return Ok(false);
    };
    if kind != "status"
        || last_actor != Some(actor_id)
        || Utc::now() - created_at > chrono::Duration::minutes(5)
    {
        return Ok(false);
    }
    let Some((burst_from, _)) = last_detail.split_once('\n') else {
        sqlx::query("UPDATE wishlist_events SET detail = $1, created_at = NOW() WHERE id = $2")
            .bind(next)
            .bind(id)
            .execute(pool)
            .await?;
        return Ok(true);
    };
    if burst_from == next {
        sqlx::query("DELETE FROM wishlist_events WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await?;
        return Ok(true);
    }
    sqlx::query("UPDATE wishlist_events SET detail = $1, created_at = NOW() WHERE id = $2")
        .bind(format!("{burst_from}\n{next}"))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(true)
}

#[cfg(feature = "ssr")]
#[cfg(feature = "ssr")]
fn parse_label_change(detail: &str) -> Option<(bool, String, String)> {
    let mut changes = parse_label_changes(detail);
    (changes.len() == 1).then(|| changes.remove(0))
}

#[cfg(feature = "ssr")]
fn parse_label_changes(detail: &str) -> Vec<(bool, String, String)> {
    let parts = detail.split('\n').collect::<Vec<_>>();
    if parts.len() < 3 || !parts.len().is_multiple_of(3) {
        return Vec::new();
    }
    parts
        .chunks(3)
        .map(|chunk| match chunk[0] {
            "added" => Some((true, chunk[1].to_string(), chunk[2].to_string())),
            "removed" => Some((false, chunk[1].to_string(), chunk[2].to_string())),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

#[cfg(feature = "ssr")]
fn label_changes_detail(changes: &[(bool, String, String)]) -> String {
    changes
        .iter()
        .map(|(added, name, color)| {
            format!(
                "{}\n{name}\n{color}",
                if *added { "added" } else { "removed" }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(feature = "ssr")]
async fn insert_event(
    pool: &PgPool,
    target: ProgramEntryRef,
    actor_id: Uuid,
    actor_name: &str,
    kind: &str,
    detail: &str,
) -> Result<(), sqlx::Error> {
    let (item_id, medley_id) = split_target(target);
    sqlx::query(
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
    .await?;
    Ok(())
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
    attachment_ids: &[Uuid],
    stored: &[(String, String)],
    files: &[IncomingFile],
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
    for ((attachment_id, (file_name, content_type)), file) in
        attachment_ids.iter().zip(stored).zip(files)
    {
        sqlx::query(
            "INSERT INTO wishlist_attachments (id, comment_id, file_name, content_type, size)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(attachment_id)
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
async fn write_files(
    target: ProgramEntryRef,
    attachment_ids: &[Uuid],
    files: &[IncomingFile],
) -> Result<(), DiscussionError> {
    if files.is_empty() {
        return Ok(());
    }
    tokio::fs::create_dir_all(discussion_dir(target))
        .await
        .map_err(|error| DiscussionError::Database(sqlx::Error::Io(error)))?;
    for (attachment_id, file) in attachment_ids.iter().zip(files) {
        tokio::fs::write(attachment_path(target, *attachment_id), &file.bytes)
            .await
            .map_err(|error| DiscussionError::Database(sqlx::Error::Io(error)))?;
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn remove_files(target: ProgramEntryRef, attachment_ids: &[Uuid]) {
    for attachment_id in attachment_ids {
        if let Err(error) = tokio::fs::remove_file(attachment_path(target, *attachment_id)).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "Could not remove discussion file");
        }
    }
}

#[cfg(feature = "ssr")]
async fn load_comments(
    pool: &PgPool,
    target: ProgramEntryRef,
) -> Result<Vec<DiscussionComment>, DiscussionError> {
    let (item_id, medley_id) = split_target(target);
    let rows = sqlx::query_as::<
        _,
        (
            Uuid,
            Option<Uuid>,
            Option<Uuid>,
            String,
            String,
            DateTime<Utc>,
            Option<DateTime<Utc>>,
            Option<DateTime<Utc>>,
            bool,
            bool,
        ),
    >(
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

    let parents_with_replies: std::collections::HashSet<Uuid> = rows
        .iter()
        .filter(|row| row.7.is_none())
        .filter_map(|row| row.1)
        .collect();
    let mut comments = Vec::new();
    for (
        id,
        parent_id,
        author_id,
        author_name,
        body,
        created_at,
        edited_at,
        deleted_at,
        thread,
        resolved,
    ) in rows
    {
        let deleted = deleted_at.is_some();
        if deleted && (parent_id.is_some() || !parents_with_replies.contains(&id)) {
            continue;
        }
        comments.push(DiscussionComment {
            id,
            parent_id,
            thread: thread || parents_with_replies.contains(&id),
            resolved,
            author_id,
            author_name,
            html: String::new(),
            body,
            created_at,
            edited_at,
            deleted,
            attachments: attachments
                .iter()
                .filter(|(comment_id, ..)| *comment_id == id)
                .map(
                    |(_, attachment_id, file_name, content_type, size)| DiscussionAttachment {
                        id: *attachment_id,
                        file_name: file_name.clone(),
                        content_type: content_type.clone(),
                        size: *size,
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
async fn comment_write_error(pool: &PgPool, comment_id: Uuid) -> Result<(), DiscussionError> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_comments WHERE id = $1)")
            .bind(comment_id)
            .fetch_one(pool)
            .await?;
    Err(if exists {
        DiscussionError::Forbidden
    } else {
        DiscussionError::NotFound
    })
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

#[cfg(all(test, feature = "ssr"))]
#[path = "discussion_tests.rs"]
mod tests;
