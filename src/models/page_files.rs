#[cfg(feature = "ssr")]
use super::discussion::{
    DiscussionError, IncomingFile, attachment_path, ensure_target, split_target, target_from_ids,
    validate_attachment,
};
use serde::{Deserialize, Serialize};
#[cfg(feature = "ssr")]
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageFile {
    pub id: Uuid,
    pub file_name: String,
    pub uploaded_by: Option<Uuid>,
}

#[cfg(feature = "ssr")]
pub async fn list_files(
    pool: &PgPool,
    target: crate::models::ProgramEntryRef,
) -> Result<Vec<PageFile>, DiscussionError> {
    ensure_target(pool, target).await?;
    let (item_id, medley_id) = split_target(target);
    let rows = sqlx::query_as::<_, (Uuid, String, Option<Uuid>)>(
        "SELECT id, file_name, uploaded_by
         FROM wishlist_files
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
        .map(|(id, file_name, uploaded_by)| PageFile {
            id,
            file_name,
            uploaded_by,
        })
        .collect())
}

#[cfg(feature = "ssr")]
pub async fn save_files(
    pool: &PgPool,
    target: crate::models::ProgramEntryRef,
    uploaded_by: Uuid,
    files: &[IncomingFile],
) -> Result<(), DiscussionError> {
    ensure_target(pool, target).await?;
    if files.is_empty() {
        return Err(DiscussionError::InvalidFile);
    }
    let (item_id, medley_id) = split_target(target);
    let mut stored = Vec::new();
    for file in files {
        stored.push((
            Uuid::new_v4(),
            validate_attachment(&file.file_name, &file.bytes)?,
            file,
        ));
    }
    let mut written = Vec::new();
    for (id, _, file) in &stored {
        let path = attachment_path(target, *id);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|error| DiscussionError::Database(sqlx::Error::Io(error)))?;
        }
        if let Err(error) = tokio::fs::write(&path, &file.bytes).await {
            remove_written(&written).await;
            return Err(DiscussionError::Database(sqlx::Error::Io(error)));
        }
        written.push(path);
    }
    let mut transaction = pool.begin().await?;
    for (id, (file_name, content_type), file) in &stored {
        sqlx::query(
            "INSERT INTO wishlist_files
                (id, wishlist_item_id, medley_id, uploaded_by, file_name, content_type, size)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(item_id)
        .bind(medley_id)
        .bind(uploaded_by)
        .bind(file_name)
        .bind(content_type)
        .bind(file.bytes.len() as i32)
        .execute(&mut *transaction)
        .await?;
    }
    if let Err(error) = transaction.commit().await {
        remove_written(&written).await;
        return Err(error.into());
    }
    Ok(())
}

#[cfg(feature = "ssr")]
pub async fn load_file(
    pool: &PgPool,
    file_id: Uuid,
) -> Result<(crate::models::ProgramEntryRef, String, String), DiscussionError> {
    let row: Option<(Option<Uuid>, Option<Uuid>, String, String)> = sqlx::query_as(
        "SELECT wishlist_item_id, medley_id, file_name, content_type
         FROM wishlist_files WHERE id = $1",
    )
    .bind(file_id)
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

#[cfg(feature = "ssr")]
pub async fn delete_file(
    pool: &PgPool,
    file_id: Uuid,
    member_id: Uuid,
    is_admin: bool,
) -> Result<(), DiscussionError> {
    let row: Option<(Option<Uuid>, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT wishlist_item_id, medley_id, uploaded_by FROM wishlist_files WHERE id = $1",
    )
    .bind(file_id)
    .fetch_optional(pool)
    .await?;
    let Some((item_id, medley_id, uploaded_by)) = row else {
        return Err(DiscussionError::NotFound);
    };
    if !is_admin && uploaded_by != Some(member_id) {
        return Err(DiscussionError::Forbidden);
    }
    let target = target_from_ids(item_id, medley_id)?;
    sqlx::query("DELETE FROM wishlist_files WHERE id = $1")
        .bind(file_id)
        .execute(pool)
        .await?;
    let _ = tokio::fs::remove_file(attachment_path(target, file_id)).await;
    Ok(())
}

#[cfg(feature = "ssr")]
async fn remove_written(paths: &[std::path::PathBuf]) {
    for path in paths {
        let _ = tokio::fs::remove_file(path).await;
    }
}

#[cfg(all(test, feature = "ssr"))]
#[path = "page_files_tests.rs"]
mod tests;
