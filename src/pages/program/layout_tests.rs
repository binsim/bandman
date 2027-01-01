use super::*;
use crate::models::WishlistCategory;

fn song(id: u128, position: i32, round_id: Option<uuid::Uuid>) -> WishlistItem {
    WishlistItem {
        id: uuid::Uuid::from_u128(id),
        proposed_by_id: None,
        medley_id: None,
        medley_position: None,
        medley_size: None,
        medley_created_by_id: None,
        medley_created_by: None,
        medley_name: None,
        medley_description: String::new(),
        title: format!("Song {id}"),
        description: String::new(),
        artist: None,
        link: None,
        link_title: None,
        tempo: None,
        musical_key: None,
        targets: Vec::new(),
        category: WishlistCategory::Song,
        status: crate::models::WishlistStatus::Open,
        song_category: None,
        labels: Vec::new(),
        medley_category: None,
        medley_labels: Vec::new(),
        feedback: Vec::new(),
        proposed_by: String::new(),
        created_at: chrono::Utc::now(),
        program_position: Some(position),
        round_id,
        plan_only: false,
        on_plan: false,
    }
}

fn round(id: u128, position: i32) -> ProgramRound {
    ProgramRound {
        id: uuid::Uuid::from_u128(id),
        category_id: None,
        name: None,
        position,
    }
}

fn song_entry(id: u128) -> ProgramEntryRef {
    ProgramEntryRef::Song(uuid::Uuid::from_u128(id))
}

#[test]
fn drop_moves_a_song_into_a_round() {
    let round_id = uuid::Uuid::from_u128(10);
    let mut items = vec![song(1, 0, None), song(2, 1, None)];
    let rounds = vec![round(10, 0)];

    apply_drop(&mut items, &rounds, None, song_entry(1), Some(round_id), 0);

    assert_eq!(items[0].round_id, Some(round_id));
    assert_eq!(items[0].program_position, Some(0));
    assert_eq!(items[1].round_id, None);
    assert_eq!(
        category_layout(&items, &rounds, None)[0].entries,
        vec![song_entry(1)]
    );
}

#[test]
fn empty_round_is_removed_after_its_last_song_leaves() {
    let round_id = uuid::Uuid::from_u128(10);
    let mut items = vec![song(1, 0, Some(round_id))];
    let mut rounds = vec![round(10, 0)];

    apply_drop(&mut items, &rounds, None, song_entry(1), None, 0);
    drop_empty_rounds(&items, &mut rounds, None);

    assert!(rounds.is_empty());
    assert_eq!(items[0].round_id, None);
}

#[test]
fn dissolving_a_round_appends_its_songs_to_no_round() {
    let round_id = uuid::Uuid::from_u128(10);
    let mut items = vec![song(1, 0, None), song(2, 0, Some(round_id))];
    let mut rounds = vec![round(10, 0)];

    dissolve_round(&mut items, &mut rounds, round_id, None);

    assert!(rounds.is_empty());
    assert_eq!(items[0].program_position, Some(0));
    assert_eq!(items[1].round_id, None);
    assert_eq!(items[1].program_position, Some(1));
}

#[test]
fn songs_can_swap_order_inside_a_round() {
    let round_id = uuid::Uuid::from_u128(10);
    let mut items = vec![song(1, 0, Some(round_id)), song(2, 1, Some(round_id))];
    let rounds = vec![round(10, 0)];

    assert!(move_entry_by(&mut items, &rounds, song_entry(1), 1));
    assert_eq!(items[0].program_position, Some(1));
    assert_eq!(items[1].program_position, Some(0));
    assert!(!move_entry_by(&mut items, &rounds, song_entry(2), -1));
}
