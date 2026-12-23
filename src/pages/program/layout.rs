use crate::models::{ProgramEntryRef, ProgramRound, ProgramRoundLayout, WishlistItem};

pub(super) fn item_matches_entry(item: &WishlistItem, entry: ProgramEntryRef) -> bool {
    match entry {
        ProgramEntryRef::Song(id) => item.id == id,
        ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
    }
}

pub(super) fn entry_category(item: &WishlistItem) -> Option<uuid::Uuid> {
    let category = if item.medley_id.is_some() {
        &item.medley_category
    } else {
        &item.song_category
    };
    category.as_ref().map(|category| category.id)
}

pub(super) fn entry_category_id(
    items: &[WishlistItem],
    entry: ProgramEntryRef,
) -> Option<Option<uuid::Uuid>> {
    items
        .iter()
        .find(|item| item_matches_entry(item, entry))
        .map(entry_category)
}

pub(super) fn entry_round_id(
    items: &[WishlistItem],
    entry: ProgramEntryRef,
) -> Option<Option<uuid::Uuid>> {
    items
        .iter()
        .find(|item| item_matches_entry(item, entry))
        .map(|item| item.round_id)
}

/// Program entries of one category in display order: songs and medleys with their parts.
pub(super) fn category_entries(
    items: &[WishlistItem],
    category_id: Option<uuid::Uuid>,
) -> Vec<(ProgramEntryRef, Vec<WishlistItem>)> {
    let mut sorted: Vec<WishlistItem> = items
        .iter()
        .filter(|item| entry_category(item) == category_id)
        .cloned()
        .collect();
    sorted.sort_by_key(|item| (item.program_position, item.medley_position));
    let mut entries: Vec<(ProgramEntryRef, Vec<WishlistItem>)> = Vec::new();
    for item in sorted {
        match item.medley_id {
            Some(medley_id) => {
                if let Some((_, songs)) = entries
                    .iter_mut()
                    .find(|(entry, _)| *entry == ProgramEntryRef::Medley(medley_id))
                {
                    songs.push(item);
                } else {
                    entries.push((ProgramEntryRef::Medley(medley_id), vec![item]));
                }
            }
            None => entries.push((ProgramEntryRef::Song(item.id), vec![item])),
        }
    }
    entries
}

/// Builds the layout of a category from the current items, in round order.
pub(super) fn category_layout(
    items: &[WishlistItem],
    rounds: &[ProgramRound],
    category_id: Option<uuid::Uuid>,
) -> Vec<ProgramRoundLayout> {
    let entries = category_entries(items, category_id);
    let mut category_rounds: Vec<&ProgramRound> = rounds
        .iter()
        .filter(|round| round.category_id == category_id)
        .collect();
    category_rounds.sort_by_key(|round| round.position);
    category_rounds
        .iter()
        .map(|round| Some(round.id))
        .chain(std::iter::once(None))
        .map(|round_id| ProgramRoundLayout {
            round_id,
            entries: entries
                .iter()
                .filter(|(_, songs)| songs[0].round_id == round_id)
                .map(|(entry, _)| *entry)
                .collect(),
        })
        .collect()
}

pub(super) fn category_round_ids(
    rounds: &[ProgramRound],
    category_id: Option<uuid::Uuid>,
) -> Vec<uuid::Uuid> {
    let mut list: Vec<&ProgramRound> = rounds
        .iter()
        .filter(|round| round.category_id == category_id)
        .collect();
    list.sort_by_key(|round| round.position);
    list.iter().map(|round| round.id).collect()
}

fn apply_round_order(rounds: &mut [ProgramRound], ordered: &[uuid::Uuid]) {
    for round in rounds.iter_mut() {
        if let Some(position) = ordered.iter().position(|id| *id == round.id) {
            round.position = position as i32;
        }
    }
}

/// Moves `round_id` to `index` among the rounds of its category.
pub(super) fn move_round_to(
    rounds: &mut [ProgramRound],
    round_id: uuid::Uuid,
    index: usize,
) -> Option<uuid::Uuid> {
    let category_id = rounds
        .iter()
        .find(|round| round.id == round_id)
        .map(|round| round.category_id)?;
    let mut ordered = category_round_ids(rounds, category_id);
    let from = ordered.iter().position(|id| *id == round_id)?;
    ordered.remove(from);
    let index = index.min(ordered.len());
    ordered.insert(index, round_id);
    apply_round_order(rounds, &ordered);
    category_id
}

/// Drops rounds of `category_id` that no longer hold an entry, then closes the gaps.
pub(super) fn drop_empty_rounds(
    items: &[WishlistItem],
    rounds: &mut Vec<ProgramRound>,
    category_id: Option<uuid::Uuid>,
) {
    rounds.retain(|round| {
        round.category_id != category_id || items.iter().any(|item| item.round_id == Some(round.id))
    });
    let ordered = category_round_ids(rounds, category_id);
    apply_round_order(rounds, &ordered);
}

/// Moves every entry of `round_id` to "no round" and removes the round.
#[cfg(any(test, feature = "hydrate"))]
pub(super) fn dissolve_round(
    items: &mut [WishlistItem],
    rounds: &mut Vec<ProgramRound>,
    round_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
) {
    let start_position = category_entries(items, category_id)
        .into_iter()
        .filter(|(_, songs)| songs[0].round_id.is_none())
        .count() as i32;
    let moving: Vec<ProgramEntryRef> = category_entries(items, category_id)
        .into_iter()
        .filter(|(_, songs)| songs[0].round_id == Some(round_id))
        .map(|(entry, _)| entry)
        .collect();
    for (offset, entry) in moving.into_iter().enumerate() {
        let position = start_position + offset as i32;
        for item in items
            .iter_mut()
            .filter(|item| item_matches_entry(item, entry))
        {
            item.round_id = None;
            item.program_position = Some(position);
        }
    }
    rounds.retain(|round| round.id != round_id);
    let ordered = category_round_ids(rounds, category_id);
    apply_round_order(rounds, &ordered);
}

pub(super) fn category_entry_slots(
    items: &[WishlistItem],
    rounds: &[ProgramRound],
    category_id: Option<uuid::Uuid>,
) -> Vec<(ProgramEntryRef, Option<uuid::Uuid>, usize)> {
    category_layout(items, rounds, category_id)
        .into_iter()
        .flat_map(|group| {
            group
                .entries
                .into_iter()
                .enumerate()
                .map(move |(index, entry)| (entry, group.round_id, index))
        })
        .collect()
}

pub(super) fn entry_slot(
    items: &[WishlistItem],
    rounds: &[ProgramRound],
    category_id: Option<uuid::Uuid>,
    entry: ProgramEntryRef,
) -> Option<(usize, Option<uuid::Uuid>)> {
    category_entry_slots(items, rounds, category_id)
        .into_iter()
        .enumerate()
        .find(|(_, (current, _, _))| *current == entry)
        .map(|(index, (_, round_id, _))| (index, round_id))
}

/// Moves `entry` one step up or down inside its current round.
pub(super) fn move_entry_by(
    items: &mut [WishlistItem],
    rounds: &[ProgramRound],
    entry: ProgramEntryRef,
    delta: i32,
) -> bool {
    let Some(category_id) = entry_category_id(items, entry) else {
        return false;
    };
    let slots = category_entry_slots(items, rounds, category_id);
    let Some(index) = slots.iter().position(|(current, _, _)| *current == entry) else {
        return false;
    };
    let current_round = slots[index].1;
    if current_round.is_none() {
        return false;
    }
    let neighbour = if delta < 0 {
        index
            .checked_sub(1)
            .and_then(|prev| slots.get(prev).copied())
    } else {
        slots.get(index + 1).copied()
    };
    let Some((_, target_round, target_index)) = neighbour else {
        return false;
    };
    if target_round != current_round {
        return false;
    }
    apply_drop(
        items,
        rounds,
        category_id,
        entry,
        target_round,
        target_index,
    );
    true
}

/// Appends `entry` to `round_id` (`None` = no round) of its category.
pub(super) fn place_entry(
    items: &mut [WishlistItem],
    rounds: &[ProgramRound],
    entry: ProgramEntryRef,
    round_id: Option<uuid::Uuid>,
) -> bool {
    let Some(category_id) = entry_category_id(items, entry) else {
        return false;
    };
    let current_round = entry_round_id(items, entry).flatten();
    if current_round == round_id {
        return false;
    }
    apply_drop(items, rounds, category_id, entry, round_id, usize::MAX);
    true
}

/// Applies a drop locally: moves `entry` into `round_id` at `index`.
pub(super) fn apply_drop(
    items: &mut [WishlistItem],
    rounds: &[ProgramRound],
    category_id: Option<uuid::Uuid>,
    entry: ProgramEntryRef,
    round_id: Option<uuid::Uuid>,
    index: usize,
) {
    let mut layout = category_layout(items, rounds, category_id);
    for group in layout.iter_mut() {
        group.entries.retain(|existing| *existing != entry);
    }
    let Some(group) = layout.iter_mut().find(|group| group.round_id == round_id) else {
        return;
    };
    let index = index.min(group.entries.len());
    group.entries.insert(index, entry);
    for group in &layout {
        for (position, entry) in group.entries.iter().enumerate() {
            for item in items
                .iter_mut()
                .filter(|item| item_matches_entry(item, *entry))
            {
                item.round_id = group.round_id;
                item.program_position = Some(position as i32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
            title: format!("Song {id}"),
            artist: None,
            link: None,
            link_title: None,
            tempo: None,
            musical_key: None,
            targets: Vec::new(),
            category: WishlistCategory::Song,
            song_category: None,
            labels: Vec::new(),
            medley_category: None,
            medley_labels: Vec::new(),
            feedback: Vec::new(),
            proposed_by: String::new(),
            created_at: chrono::Utc::now(),
            program_position: Some(position),
            round_id,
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
}
