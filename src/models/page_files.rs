#[cfg(feature = "ssr")]
use super::discussion::{
    DiscussionError, IncomingFile, ensure_target, remove_files, split_target, target_from_ids,
    validated_uploads, write_files,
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
    let stored = validated_uploads(files)?;
    let ids: Vec<Uuid> = stored.iter().map(|(id, _, _)| *id).collect();
    write_files(target, &ids, files).await?;
    let saved = async {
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
        transaction.commit().await?;
        Ok::<(), DiscussionError>(())
    }
    .await;
    if saved.is_err() {
        remove_files(target, &ids).await;
    }
    saved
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
    remove_files(target, &[file_id]).await;
    Ok(())
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::discussion::{DiscussionError, IncomingFile, attachment_path};
    use crate::models::{Member, MemberRole, ProgramEntryRef, WishlistCategory, WishlistItem};
    use sqlx::PgPool;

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

    #[sqlx::test(migrations = "./migrations")]
    async fn uploads_lists_and_deletes_page_files(pool: PgPool) {
        let owner = member(&pool, "Owner").await;
        let other = member(&pool, "Other").await;
        let item = song(&pool, "File song", &owner).await;
        let target = ProgramEntryRef::Song(item.id);
        save_files(
            &pool,
            target,
            owner.id,
            &[IncomingFile {
                file_name: "score.pdf".into(),
                bytes: b"%PDF-1.4 test".to_vec(),
            }],
        )
        .await
        .unwrap();

        let files = list_files(&pool, target).await.unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file_name, "score.pdf");
        assert!(attachment_path(target, files[0].id).exists());

        assert!(matches!(
            delete_file(&pool, files[0].id, other.id, false).await,
            Err(DiscussionError::Forbidden)
        ));
        delete_file(&pool, files[0].id, owner.id, false)
            .await
            .unwrap();
        assert!(list_files(&pool, target).await.unwrap().is_empty());
        assert!(!attachment_path(target, files[0].id).exists());
    }
}
