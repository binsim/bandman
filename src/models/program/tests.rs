use super::*;
use crate::models::song_metadata::SongCategory;
use crate::models::wishlist::WishlistError;
use crate::models::{Member, WishlistCategory, WishlistItem, WishlistSongDetails, WishlistStatus};

async fn admin(pool: &PgPool) -> Member {
    Member::find_active_by_name(pool, "Admin")
        .await
        .unwrap()
        .expect("migration seeds an admin")
}

async fn song(pool: &PgPool, title: &str) -> WishlistItem {
    let member = admin(pool).await;
    WishlistItem::create_with_music_details(
        pool,
        WishlistSongDetails {
            title,
            artist: None,
            link: None,
            link_title: None,
            tempo: None,
            musical_key: None,
        },
        &[],
        WishlistCategory::Song,
        member.id,
        &member.name,
    )
    .await
    .unwrap()
}

async fn feedback_count(pool: &PgPool, item_id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM wishlist_feedback WHERE wishlist_item_id = $1")
        .bind(item_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn program_song(items: &[WishlistItem], id: Uuid) -> &WishlistItem {
    items
        .iter()
        .find(|item| item.id == id)
        .expect("song in program")
}

#[sqlx::test(migrations = "./migrations")]
async fn moving_a_song_takes_it_out_of_the_wishlist_and_clears_feedback(pool: PgPool) {
    let member = admin(&pool).await;
    let item = song(&pool, "Program song").await;
    WishlistItem::set_feedback(&pool, item.id, member.id, Some(WishlistCategory::Song))
        .await
        .unwrap();

    move_song(&pool, item.id).await.unwrap();

    assert!(WishlistItem::list(&pool).await.unwrap().is_empty());
    let (items, _) = list(&pool).await.unwrap();
    let moved = program_song(&items, item.id);
    assert_eq!(moved.program_position, Some(0));
    assert_eq!(moved.round_id, None);
    assert_eq!(feedback_count(&pool, item.id).await, 0);
    assert!(matches!(
        move_song(&pool, item.id).await,
        Err(ProgramError::AlreadyInProgram)
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn rejected_songs_and_open_threads_block_moving_to_program(pool: PgPool) {
    let member = admin(&pool).await;
    let rejected = song(&pool, "Rejected program song").await;
    WishlistItem::set_song_status(
        &pool,
        rejected.id,
        WishlistStatus::Rejected,
        member.id,
        true,
    )
    .await
    .unwrap();
    assert!(matches!(
        move_song(&pool, rejected.id).await,
        Err(ProgramError::Rejected)
    ));

    let open = song(&pool, "Threaded program song").await;
    crate::models::discussion::create_comment(
        &pool,
        ProgramEntryRef::Song(open.id),
        None,
        member.id,
        &member.name,
        "Please check this",
        &[],
        true,
    )
    .await
    .unwrap();
    assert!(matches!(
        move_song(&pool, open.id).await,
        Err(ProgramError::OpenThreads)
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn medleys_move_as_a_whole(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Medley one").await;
    let second = song(&pool, "Medley two").await;
    let medley_id =
        WishlistItem::create_medley(&pool, &[first.id, second.id], "Program medley", member.id)
            .await
            .unwrap();
    WishlistItem::set_feedback(&pool, second.id, member.id, Some(WishlistCategory::Medley))
        .await
        .unwrap();

    assert!(matches!(
        move_song(&pool, first.id).await,
        Err(ProgramError::SongInMedley)
    ));
    move_medley(&pool, medley_id).await.unwrap();

    assert!(WishlistItem::list(&pool).await.unwrap().is_empty());
    let (items, _) = list(&pool).await.unwrap();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.medley_id == Some(medley_id)));
    assert_eq!(program_song(&items, first.id).program_position, Some(0));
    assert_eq!(feedback_count(&pool, second.id).await, 0);

    assert!(matches!(
        WishlistItem::disband_medley(&pool, medley_id, member.id, true).await,
        Err(WishlistError::InProgram)
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn wishlist_only_actions_reject_program_songs(pool: PgPool) {
    let member = admin(&pool).await;
    let item = song(&pool, "Locked song").await;
    let other = song(&pool, "Other song").await;
    move_song(&pool, item.id).await.unwrap();

    assert!(matches!(
        WishlistItem::set_feedback(&pool, item.id, member.id, Some(WishlistCategory::Song)).await,
        Err(WishlistError::InProgram)
    ));
    assert!(matches!(
        WishlistItem::move_category(&pool, item.id, None).await,
        Err(WishlistError::InProgram)
    ));
    assert!(matches!(
        WishlistItem::create_medley(&pool, &[item.id, other.id], "Mixed", member.id).await,
        Err(WishlistError::InProgram)
    ));

    WishlistItem::update_song_title(&pool, item.id, member.id, true, "Locked song edited", None)
        .await
        .expect("editing details stays possible for program songs");

    WishlistItem::delete(&pool, item.id, member.id, true)
        .await
        .expect("program songs can still be deleted");
    assert!(list(&pool).await.unwrap().0.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn rounds_hold_entries_and_release_them_when_deleted(pool: PgPool) {
    let category = SongCategory::create(&pool, "Standard").await.unwrap();
    let first = song(&pool, "First").await;
    let second = song(&pool, "Second").await;
    for item in [&first, &second] {
        WishlistItem::move_category(&pool, item.id, Some(category.id))
            .await
            .unwrap();
        move_song(&pool, item.id).await.unwrap();
    }
    let round = create_round(&pool, Some(category.id), Some("  Walzer "))
        .await
        .unwrap();
    assert_eq!(round.name.as_deref(), Some("Walzer"));
    rename_round(&pool, round.id, Some("")).await.unwrap();
    assert_eq!(list_rounds(&pool).await.unwrap()[0].name, None);

    save_layout(
        &pool,
        Some(category.id),
        &[
            ProgramRoundLayout {
                round_id: Some(round.id),
                entries: vec![ProgramEntryRef::Song(second.id)],
            },
            ProgramRoundLayout {
                round_id: None,
                entries: vec![ProgramEntryRef::Song(first.id)],
            },
        ],
    )
    .await
    .unwrap();
    let (items, _) = list(&pool).await.unwrap();
    assert_eq!(program_song(&items, second.id).round_id, Some(round.id));
    assert_eq!(program_song(&items, second.id).program_position, Some(0));
    assert_eq!(program_song(&items, first.id).round_id, None);

    save_layout(
        &pool,
        Some(category.id),
        &[ProgramRoundLayout {
            round_id: None,
            entries: vec![
                ProgramEntryRef::Song(first.id),
                ProgramEntryRef::Song(second.id),
            ],
        }],
    )
    .await
    .unwrap();
    let (items, rounds) = list(&pool).await.unwrap();
    assert!(rounds.is_empty());
    assert!(items.iter().all(|item| item.round_id.is_none()));

    let round = create_round(&pool, Some(category.id), None).await.unwrap();
    save_layout(
        &pool,
        Some(category.id),
        &[
            ProgramRoundLayout {
                round_id: Some(round.id),
                entries: vec![ProgramEntryRef::Song(second.id)],
            },
            ProgramRoundLayout {
                round_id: None,
                entries: vec![ProgramEntryRef::Song(first.id)],
            },
        ],
    )
    .await
    .unwrap();

    assert!(matches!(
        save_layout(
            &pool,
            Some(category.id),
            &[ProgramRoundLayout {
                round_id: Some(round.id),
                entries: vec![ProgramEntryRef::Song(second.id)],
            }],
        )
        .await,
        Err(ProgramError::LayoutMismatch)
    ));
    assert!(matches!(
        save_layout(
            &pool,
            None,
            &[ProgramRoundLayout {
                round_id: None,
                entries: vec![
                    ProgramEntryRef::Song(first.id),
                    ProgramEntryRef::Song(second.id)
                ],
            }],
        )
        .await,
        Err(ProgramError::LayoutMismatch)
    ));

    delete_round(&pool, round.id).await.unwrap();
    let (items, rounds) = list(&pool).await.unwrap();
    assert!(rounds.is_empty());
    assert!(items.iter().all(|item| item.round_id.is_none()));
    assert_eq!(program_song(&items, first.id).program_position, Some(0));
    assert_eq!(program_song(&items, second.id).program_position, Some(1));
}

#[test]
fn round_names_are_trimmed_and_bounded() {
    assert_eq!(normalize_round_name(Some("  ")).unwrap(), None);
    assert_eq!(
        normalize_round_name(Some(" Cha-Cha ")).unwrap().as_deref(),
        Some("Cha-Cha")
    );
    assert!(normalize_round_name(Some(&"x".repeat(61))).is_err());
}
