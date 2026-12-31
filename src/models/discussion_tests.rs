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
    edit_comment(&pool, parent, author.id, "Edited")
        .await
        .unwrap();
    assert!(matches!(
        delete_comment(&pool, parent, other.id, false).await,
        Err(DiscussionError::Forbidden)
    ));

    delete_comment(&pool, parent, admin.id, true).await.unwrap();
    let thread = load_thread(&pool, target).await.unwrap();
    let deleted = thread
        .comments
        .iter()
        .find(|comment| comment.id == parent)
        .unwrap();
    assert!(deleted.deleted);
    assert!(thread.comments.iter().any(|comment| comment.id == reply));

    delete_comment(&pool, reply, other.id, false).await.unwrap();
    delete_comment(&pool, started, author.id, false)
        .await
        .unwrap();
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
    let (comment_id, attachment_id) = comment_with_file(&pool, target, &admin, "score.pdf").await;
    assert!(file_exists(target, attachment_id));

    delete_comment(&pool, comment_id, admin.id, true)
        .await
        .unwrap();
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
    let medley_id = WishlistItem::create_medley(&pool, &[first.id, second.id], "Pair", admin.id)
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
    let (_, special_file) = comment_with_file(&pool, special_target, &admin, "special.pdf").await;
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
    record_status_event(
        &pool,
        target,
        author.id,
        &author.name,
        "open",
        "in_progress",
    )
    .await;
    record_status_event(
        &pool,
        target,
        author.id,
        &author.name,
        "in_progress",
        "ready",
    )
    .await;
    let events = load_thread(&pool, target).await.unwrap().events;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].detail, "open\nready");

    record_status_event(&pool, target, author.id, &author.name, "ready", "open").await;
    assert!(load_thread(&pool, target).await.unwrap().events.is_empty());
}
