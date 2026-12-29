use super::*;
use crate::models::program::{self, ProgramEntryRef};
use crate::models::wishlist::WishlistError;
use crate::models::{Member, WishlistCategory, WishlistItem, WishlistSongDetails};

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

fn catalog_ids(entries: &[PlanEntry]) -> Vec<ProgramEntryRef> {
    entries.iter().map(|entry| entry.kind).collect()
}

async fn plan_only_songs(pool: &PgPool) -> Vec<WishlistItem> {
    WishlistItem::list_catalog(pool)
        .await
        .unwrap()
        .into_iter()
        .filter(|song| song.plan_only)
        .collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn songs_and_medleys_can_be_added_once(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Plan one").await;
    let second = song(&pool, "Plan two").await;
    let third = song(&pool, "Plan three").await;
    let medley_id =
        WishlistItem::create_medley(&pool, &[second.id, third.id], "Plan medley", member.id)
            .await
            .unwrap();

    add_entry(
        &pool,
        ProgramEntryRef::Song(first.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    add_entry(&pool, ProgramEntryRef::Medley(medley_id), PlanSection::Next)
        .await
        .unwrap();

    assert!(matches!(
        add_entry(&pool, ProgramEntryRef::Song(first.id), PlanSection::Repeat).await,
        Err(PlanError::AlreadyOnPlan)
    ));
    assert!(matches!(
        add_entry(&pool, ProgramEntryRef::Song(second.id), PlanSection::Next).await,
        Err(PlanError::SongInMedley)
    ));

    let entries = list(&pool).await.unwrap();
    assert_eq!(
        catalog_ids(&entries),
        vec![
            ProgramEntryRef::Song(first.id),
            ProgramEntryRef::Medley(medley_id)
        ]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn entries_can_move_within_and_across_sections(pool: PgPool) {
    let first = song(&pool, "Move one").await;
    let second = song(&pool, "Move two").await;
    let third = song(&pool, "Move three").await;
    let a = add_entry(
        &pool,
        ProgramEntryRef::Song(first.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    let b = add_entry(
        &pool,
        ProgramEntryRef::Song(second.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    let c = add_entry(
        &pool,
        ProgramEntryRef::Song(third.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    move_entry(&pool, a.id, PlanSection::Preparing, None)
        .await
        .unwrap();
    let entries = list(&pool).await.unwrap();
    assert_eq!(
        catalog_ids(&entries),
        vec![
            ProgramEntryRef::Song(second.id),
            ProgramEntryRef::Song(third.id),
            ProgramEntryRef::Song(first.id)
        ]
    );

    move_entry(&pool, b.id, PlanSection::Repeat, None)
        .await
        .unwrap();
    let entries = list(&pool).await.unwrap();
    let preparing: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == PlanSection::Preparing)
        .cloned()
        .collect();
    let repeat: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == PlanSection::Repeat)
        .cloned()
        .collect();
    assert_eq!(
        catalog_ids(&preparing),
        vec![
            ProgramEntryRef::Song(third.id),
            ProgramEntryRef::Song(first.id)
        ]
    );
    assert_eq!(catalog_ids(&repeat), vec![ProgramEntryRef::Song(second.id)]);
    assert_eq!(preparing[0].position, 0);
    assert_eq!(preparing[1].position, 1);

    move_entry(&pool, a.id, PlanSection::Preparing, Some(c.id))
        .await
        .unwrap();
    let preparing: Vec<_> = list(&pool)
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| entry.section == PlanSection::Preparing)
        .collect();
    assert_eq!(
        catalog_ids(&preparing),
        vec![
            ProgramEntryRef::Song(first.id),
            ProgramEntryRef::Song(third.id)
        ]
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn entry_notes_are_saved(pool: PgPool) {
    let item = song(&pool, "Noted song").await;
    let entry = add_entry(&pool, ProgramEntryRef::Song(item.id), PlanSection::Next)
        .await
        .unwrap();
    set_entry_note(&pool, entry.id, Some("  Bridge üben  "))
        .await
        .unwrap();

    let entries = list(&pool).await.unwrap();
    assert_eq!(entries[0].note.as_deref(), Some("Bridge üben"));

    set_entry_note(&pool, entry.id, Some("   ")).await.unwrap();
    let entries = list(&pool).await.unwrap();
    assert_eq!(entries[0].note, None);
}

#[sqlx::test(migrations = "./migrations")]
async fn finishing_moves_wishlist_entries_into_the_program(pool: PgPool) {
    let member = admin(&pool).await;
    let song_item = song(&pool, "Finish song").await;
    let first = song(&pool, "Finish medley A").await;
    let second = song(&pool, "Finish medley B").await;
    let medley_id =
        WishlistItem::create_medley(&pool, &[first.id, second.id], "Finish medley", member.id)
            .await
            .unwrap();
    let song_entry = add_entry(
        &pool,
        ProgramEntryRef::Song(song_item.id),
        PlanSection::Repeat,
    )
    .await
    .unwrap();
    let medley_entry = add_entry(
        &pool,
        ProgramEntryRef::Medley(medley_id),
        PlanSection::Repeat,
    )
    .await
    .unwrap();

    finish_entry(&pool, song_entry.id).await.unwrap();
    finish_entry(&pool, medley_entry.id).await.unwrap();

    assert!(list(&pool).await.unwrap().is_empty());

    let program = WishlistItem::list_program(&pool).await.unwrap();
    assert!(program.iter().any(|item| item.id == song_item.id));
    assert!(program.iter().any(|item| item.medley_id == Some(medley_id)));
}

#[sqlx::test(migrations = "./migrations")]
async fn finishing_a_program_entry_only_removes_it_from_the_plan(pool: PgPool) {
    let item = song(&pool, "Already programmed").await;
    program::move_song(&pool, item.id).await.unwrap();
    let entry = add_entry(&pool, ProgramEntryRef::Song(item.id), PlanSection::Repeat)
        .await
        .unwrap();

    finish_entry(&pool, entry.id).await.unwrap();

    assert!(list(&pool).await.unwrap().is_empty());
    assert!(
        WishlistItem::list_program(&pool)
            .await
            .unwrap()
            .iter()
            .any(|listed| listed.id == item.id)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_song_removes_it_from_the_plan(pool: PgPool) {
    let member = admin(&pool).await;
    let item = song(&pool, "Deleted song").await;
    add_entry(
        &pool,
        ProgramEntryRef::Song(item.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    WishlistItem::delete(&pool, item.id, member.id, true)
        .await
        .unwrap();

    assert!(list(&pool).await.unwrap().is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_a_planned_song_reindexes_the_section(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Cascade one").await;
    let second = song(&pool, "Cascade two").await;
    add_entry(
        &pool,
        ProgramEntryRef::Song(first.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Song(second.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    WishlistItem::delete(&pool, first.id, member.id, true)
        .await
        .unwrap();

    let entries = list(&pool).await.unwrap();
    assert_eq!(
        catalog_ids(&entries),
        vec![ProgramEntryRef::Song(second.id)]
    );
    assert_eq!(entries[0].position, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn wishlist_delete_rejects_plan_only_songs(pool: PgPool) {
    let member = admin(&pool).await;
    let special = add_special(
        &pool,
        "Keep plan only",
        None,
        None,
        PlanSection::Preparing,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(song_id) = special.kind else {
        panic!("special wish should be a song");
    };

    assert!(matches!(
        WishlistItem::delete(&pool, song_id, member.id, true).await,
        Err(crate::models::wishlist::WishlistError::DeleteForbidden)
    ));
    assert_eq!(list(&pool).await.unwrap().len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn songs_leave_the_plan_when_they_join_a_medley(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Join one").await;
    let second = song(&pool, "Join two").await;
    let third = song(&pool, "Join three").await;
    add_entry(
        &pool,
        ProgramEntryRef::Song(first.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    add_entry(&pool, ProgramEntryRef::Song(second.id), PlanSection::Next)
        .await
        .unwrap();
    add_entry(&pool, ProgramEntryRef::Song(third.id), PlanSection::Repeat)
        .await
        .unwrap();

    let medley_id = WishlistItem::create_medley(&pool, &[first.id, second.id], "Joined", member.id)
        .await
        .unwrap();
    let entries = list(&pool).await.unwrap();
    assert_eq!(catalog_ids(&entries), vec![ProgramEntryRef::Song(third.id)]);

    WishlistItem::add_medley_items(&pool, medley_id, &[third.id])
        .await
        .unwrap();
    assert!(list(&pool).await.unwrap().is_empty());

    add_entry(
        &pool,
        ProgramEntryRef::Song(first.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap_err();
}

#[sqlx::test(migrations = "./migrations")]
async fn editing_a_medley_removes_newly_added_songs_from_the_plan(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Edit one").await;
    let second = song(&pool, "Edit two").await;
    let third = song(&pool, "Edit three").await;
    let medley_id = WishlistItem::create_medley(&pool, &[first.id, second.id], "Edited", member.id)
        .await
        .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Song(third.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    WishlistItem::update_medley(
        &pool,
        medley_id,
        &[first.id, second.id, third.id],
        "Edited",
        member.id,
        true,
    )
    .await
    .unwrap();

    assert!(list(&pool).await.unwrap().is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn special_wishes_are_plan_only_songs(pool: PgPool) {
    let member = admin(&pool).await;
    let entry = add_special(
        &pool,
        "  Gig only  ",
        Some("  Cover band  "),
        Some("https://example.com/song"),
        PlanSection::Preparing,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(song_id) = entry.kind else {
        panic!("special wish should be a song");
    };
    let songs = plan_only_songs(&pool).await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].id, song_id);
    assert_eq!(songs[0].title, "Gig only");
    assert_eq!(songs[0].artist.as_deref(), Some("Cover band"));
    assert!(songs[0].plan_only);
    assert!(WishlistItem::list(&pool).await.unwrap().is_empty());

    WishlistItem::update_song_title(&pool, song_id, member.id, false, "Gig only edited", None)
        .await
        .unwrap();
    WishlistItem::update_song_information(
        &pool,
        song_id,
        Some("http://example.com"),
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let songs = plan_only_songs(&pool).await;
    assert_eq!(songs[0].title, "Gig only edited");
    assert!(songs[0].artist.is_none());
    assert_eq!(songs[0].link.as_deref(), Some("http://example.com"));

    assert!(matches!(
        add_special(
            &pool,
            "  ",
            None,
            None,
            PlanSection::Next,
            member.id,
            &member.name
        )
        .await,
        Err(PlanError::Wishlist(WishlistError::InvalidTitle))
    ));
    assert!(matches!(
        add_special(
            &pool,
            "Ok",
            None,
            Some("ftp://example.com"),
            PlanSection::Preparing,
            member.id,
            &member.name
        )
        .await,
        Err(PlanError::Wishlist(WishlistError::InvalidLink))
    ));

    move_entry(&pool, entry.id, PlanSection::Repeat, None)
        .await
        .unwrap();
    assert!(matches!(
        finish_entry(&pool, entry.id).await,
        Err(PlanError::PlanOnlySong)
    ));
    dispose_plan_item(&pool, song_id, true).await.unwrap();
    dispose_plan_item(&pool, song_id, true).await.unwrap();
    assert!(list(&pool).await.unwrap().is_empty());
    assert!(WishlistItem::list(&pool).await.unwrap().is_empty());
    assert!(WishlistItem::list_program(&pool).await.unwrap().is_empty());
    assert!(plan_only_songs(&pool).await.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn removing_an_entry_reindexes_the_section(pool: PgPool) {
    let first = song(&pool, "Remove one").await;
    let second = song(&pool, "Remove two").await;
    let first_entry = add_entry(
        &pool,
        ProgramEntryRef::Song(first.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Song(second.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    remove_entry(&pool, first_entry.id).await.unwrap();
    let entries = list(&pool).await.unwrap();
    assert_eq!(
        catalog_ids(&entries),
        vec![ProgramEntryRef::Song(second.id)]
    );
    assert_eq!(entries[0].position, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn plan_only_songs_cannot_join_a_medley(pool: PgPool) {
    let member = admin(&pool).await;
    let wishlist_song = song(&pool, "Wishlist partner").await;
    let special = add_special(
        &pool,
        "Plan only partner",
        None,
        None,
        PlanSection::Preparing,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(special_id) = special.kind else {
        panic!("special wish should be a song");
    };

    assert!(matches!(
        WishlistItem::create_medley(
            &pool,
            &[wishlist_song.id, special_id],
            "Blocked medley",
            member.id
        )
        .await,
        Err(crate::models::wishlist::WishlistError::InvalidMedleySelection)
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn adding_a_plan_only_title_to_the_wishlist_promotes_the_song(pool: PgPool) {
    let member = admin(&pool).await;
    let special = add_special(
        &pool,
        "Shared title",
        Some("Same artist"),
        None,
        PlanSection::Next,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(song_id) = special.kind else {
        panic!("special wish should be a song");
    };

    WishlistItem::update_details(
        &pool,
        song_id,
        member.id,
        true,
        "Shared title",
        Some("Same artist"),
        Some("https://example.com/keep"),
        None,
    )
    .await
    .unwrap();

    let promoted = WishlistItem::create(
        &pool,
        "Shared title",
        Some("Same artist"),
        None,
        None,
        &[],
        WishlistCategory::Song,
        member.id,
        &member.name,
    )
    .await
    .unwrap();

    assert_eq!(promoted.id, song_id);
    assert!(!promoted.plan_only);
    assert_eq!(promoted.link.as_deref(), Some("https://example.com/keep"));
    assert!(
        WishlistItem::list(&pool)
            .await
            .unwrap()
            .iter()
            .any(|item| item.id == song_id)
    );
    assert_eq!(list(&pool).await.unwrap().len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn disposing_a_plan_only_song_can_move_it_into_the_program(pool: PgPool) {
    let member = admin(&pool).await;
    let entry = add_special(
        &pool,
        "Program later",
        None,
        None,
        PlanSection::Repeat,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(song_id) = entry.kind else {
        panic!("special wish should be a song");
    };

    dispose_plan_item(&pool, song_id, false).await.unwrap();
    dispose_plan_item(&pool, song_id, false).await.unwrap();

    assert!(list(&pool).await.unwrap().is_empty());
    assert!(plan_only_songs(&pool).await.is_empty());
    assert!(
        WishlistItem::list_program(&pool)
            .await
            .unwrap()
            .iter()
            .any(|item| item.id == song_id)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn disposing_finishes_after_the_song_already_moved_to_the_program(pool: PgPool) {
    let member = admin(&pool).await;
    let entry = add_special(
        &pool,
        "Half moved",
        None,
        None,
        PlanSection::Repeat,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(song_id) = entry.kind else {
        panic!("special wish should be a song");
    };

    program::move_song(&pool, song_id).await.unwrap();
    assert_eq!(list(&pool).await.unwrap().len(), 1);

    dispose_plan_item(&pool, song_id, false).await.unwrap();
    assert!(list(&pool).await.unwrap().is_empty());
    assert!(
        WishlistItem::list_program(&pool)
            .await
            .unwrap()
            .iter()
            .any(|item| item.id == song_id)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn dissolving_a_planned_medley_reindexes_the_section(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Dissolve one").await;
    let second = song(&pool, "Dissolve two").await;
    let leftover = song(&pool, "Stay planned").await;
    let medley_id =
        WishlistItem::create_medley(&pool, &[first.id, second.id], "Dissolve me", member.id)
            .await
            .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Medley(medley_id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Song(leftover.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    WishlistItem::remove_medley_item(&pool, medley_id, first.id)
        .await
        .unwrap();

    let entries = list(&pool).await.unwrap();
    assert_eq!(
        catalog_ids(&entries),
        vec![ProgramEntryRef::Song(leftover.id)]
    );
    assert_eq!(entries[0].position, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn disposing_a_promoted_song_only_removes_it_from_the_plan(pool: PgPool) {
    let member = admin(&pool).await;
    let entry = add_special(
        &pool,
        "Promoted wish",
        None,
        None,
        PlanSection::Preparing,
        member.id,
        &member.name,
    )
    .await
    .unwrap();
    let ProgramEntryRef::Song(song_id) = entry.kind else {
        panic!("special wish should be a song");
    };

    WishlistItem::create_with_music_details(
        &pool,
        WishlistSongDetails {
            title: "Promoted wish",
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
    .unwrap();

    dispose_plan_item(&pool, song_id, true).await.unwrap();
    assert!(list(&pool).await.unwrap().is_empty());
    assert!(
        WishlistItem::list(&pool)
            .await
            .unwrap()
            .iter()
            .any(|item| item.id == song_id)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn disbanding_a_planned_medley_reindexes_the_section(pool: PgPool) {
    let member = admin(&pool).await;
    let first = song(&pool, "Disband one").await;
    let second = song(&pool, "Disband two").await;
    let leftover = song(&pool, "Stay after disband").await;
    let medley_id =
        WishlistItem::create_medley(&pool, &[first.id, second.id], "Disband me", member.id)
            .await
            .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Medley(medley_id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();
    add_entry(
        &pool,
        ProgramEntryRef::Song(leftover.id),
        PlanSection::Preparing,
    )
    .await
    .unwrap();

    WishlistItem::disband_medley(&pool, medley_id, member.id, true)
        .await
        .unwrap();

    let entries = list(&pool).await.unwrap();
    assert_eq!(
        catalog_ids(&entries),
        vec![ProgramEntryRef::Song(leftover.id)]
    );
    assert_eq!(entries[0].position, 0);
}
