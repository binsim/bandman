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
