use super::api::program_create_round;
use super::drag::ENTRY_ATTR;
#[cfg(feature = "hydrate")]
use super::drag::entry_key;
#[cfg(feature = "hydrate")]
use super::drag::{
    DropTarget, drop_round_index_at, drop_round_on_no_round, drop_target_at, preview_dragged_item,
};
use super::{
    api::program_save_layout,
    drag::{ProgramDrag, ROUND_ATTR, category_selector},
    round::{ProgramNewRoundDrop, ProgramRoundSection},
};
use crate::pages::list_reorder::{animate_reorder, item_tops};
#[cfg(feature = "hydrate")]
use crate::pages::list_reorder::{bump_reorder_generation, clear_item_shifts};
#[cfg(feature = "hydrate")]
use crate::pages::pointer_drag::passed_threshold;
use crate::{
    models::{ProgramEntryRef, ProgramRound, ProgramRoundLayout, WishlistItem},
    pages::wishlist::cards::{MedleyCardInner, SongCardBody},
};
use leptos::prelude::*;
use leptos_fluent::tr;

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

fn entry_category(item: &WishlistItem) -> Option<uuid::Uuid> {
    let category = if item.medley_id.is_some() {
        &item.medley_category
    } else {
        &item.song_category
    };
    category.as_ref().map(|category| category.id)
}

/// Builds the layout of a category from the current signals, in round order.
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

fn category_round_ids(rounds: &[ProgramRound], category_id: Option<uuid::Uuid>) -> Vec<uuid::Uuid> {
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
fn move_round_to(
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
fn drop_empty_rounds(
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
#[cfg(feature = "hydrate")]
fn dissolve_round(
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
        for item in items.iter_mut().filter(|item| match entry {
            ProgramEntryRef::Song(id) => item.id == id,
            ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
        }) {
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

fn entry_category_id(items: &[WishlistItem], entry: ProgramEntryRef) -> Option<Option<uuid::Uuid>> {
    items.iter().find_map(|item| {
        let matches = match entry {
            ProgramEntryRef::Song(id) => item.id == id,
            ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
        };
        matches.then(|| entry_category(item))
    })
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
    let current_round = category_entry_slots(items, rounds, category_id)
        .into_iter()
        .find(|(current, _, _)| *current == entry)
        .map(|(_, round_id, _)| round_id);
    if current_round == Some(round_id) {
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
            for item in items.iter_mut().filter(|item| match entry {
                ProgramEntryRef::Song(id) => item.id == *id,
                ProgramEntryRef::Medley(id) => item.medley_id == Some(*id),
            }) {
                item.round_id = group.round_id;
                item.program_position = Some(position as i32);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlaceTarget {
    NoRound,
    Round(uuid::Uuid),
    NewRound,
}

#[derive(Clone, Copy)]
pub(super) struct ProgramEntryActions {
    pub(super) move_entry: Callback<(ProgramEntryRef, i32)>,
    pub(super) open_place: Callback<ProgramEntryRef>,
    pub(super) place_entry: Callback<(ProgramEntryRef, PlaceTarget)>,
}

#[component]
pub(super) fn ProgramListing(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    categories: Vec<crate::models::SongCategory>,
    reload: Callback<()>,
) -> impl IntoView {
    let drag = RwSignal::new(Option::<ProgramDrag>::None);
    provide_context(drag);
    let suppress_round_edit = RwSignal::new(false);
    provide_context(suppress_round_edit);
    let save_error = RwSignal::new(Option::<String>::None);
    #[cfg(feature = "hydrate")]
    let drag_snapshot = StoredValue::new(None::<(Vec<WishlistItem>, Vec<ProgramRound>)>);
    #[cfg(feature = "hydrate")]
    let last_entry_target = StoredValue::new(None::<DropTarget>);
    #[cfg(feature = "hydrate")]
    let last_round_index = StoredValue::new(None::<usize>);
    #[cfg(feature = "hydrate")]
    let last_round_dissolve = StoredValue::new(false);

    // Saves run one after another, each with the latest layout, so a fast second
    // change cannot be overwritten by the response of an earlier save.
    let save_running = StoredValue::new(false);
    let save_queued = StoredValue::new(None::<Option<uuid::Uuid>>);
    let save_category = StoredValue::new(None::<Callback<Option<uuid::Uuid>>>);
    save_category.set_value(Some(Callback::new(
        move |category_id: Option<uuid::Uuid>| {
            if save_running.get_value() {
                save_queued.set_value(Some(category_id));
                return;
            }
            save_running.set_value(true);
            let layout =
                category_layout(&items.get_untracked(), &rounds.get_untracked(), category_id);
            save_error.set(None);
            leptos::task::spawn_local(async move {
                if let Err(error) = program_save_layout(category_id, Some(layout)).await {
                    save_error.set(Some(error.to_string()));
                    reload.run(());
                }
                save_running.set_value(false);
                if let Some(next) = save_queued.get_value() {
                    save_queued.set_value(None);
                    if let Some(save) = save_category.get_value() {
                        save.run(next);
                    }
                }
            });
        },
    )));
    let save_category = Callback::new(move |category_id: Option<uuid::Uuid>| {
        if let Some(save) = save_category.get_value() {
            save.run(category_id);
        }
    });

    #[cfg(feature = "hydrate")]
    {
        let move_listener = window_event_listener(
            leptos::ev::pointermove,
            move |event: leptos::ev::PointerEvent| {
                let Some(current) = drag.get_untracked() else {
                    return;
                };
                if event.pointer_id() != current.pointer_id() {
                    return;
                }
                let (start_x, start_y) = current.start();
                let delta_x = event.client_x() - start_x;
                let delta_y = event.client_y() - start_y;
                let dragging = current.dragging() || passed_threshold(delta_x, delta_y);
                if dragging {
                    event.prevent_default();
                    if drag_snapshot.get_value().is_none() {
                        drag_snapshot
                            .set_value(Some((items.get_untracked(), rounds.get_untracked())));
                        last_entry_target.set_value(None);
                        last_round_index.set_value(None);
                        last_round_dissolve.set_value(false);
                    }
                    let next = current.moved(event.client_x(), event.client_y(), true);
                    drag.set(Some(next));
                    match next {
                        ProgramDrag::Entry(entry_drag) => {
                            if let Some(target) = drop_target_at(
                                entry_drag.x,
                                entry_drag.y,
                                entry_drag.category_id,
                                entry_drag.entry,
                            ) {
                                last_entry_target.set_value(Some(target));
                                if !target.new_round {
                                    let previous = item_tops(
                                        &category_selector(entry_drag.category_id),
                                        ENTRY_ATTR,
                                    );
                                    let before = items.get_untracked();
                                    items.update(|items| {
                                        apply_drop(
                                            items,
                                            &rounds.get_untracked(),
                                            entry_drag.category_id,
                                            entry_drag.entry,
                                            target.round_id,
                                            target.index,
                                        );
                                    });
                                    if items.get_untracked() != before {
                                        animate_reorder(
                                            previous,
                                            Some(&entry_key(entry_drag.entry)),
                                            ENTRY_ATTR,
                                        );
                                    }
                                }
                            }
                        }
                        ProgramDrag::Round(round_drag) => {
                            if drop_round_on_no_round(
                                round_drag.x,
                                round_drag.y,
                                round_drag.category_id,
                            ) {
                                last_round_dissolve.set_value(true);
                                if let Some((_, old_rounds)) = drag_snapshot.get_value()
                                    && rounds.get_untracked() != old_rounds
                                {
                                    let previous = item_tops(
                                        &category_selector(round_drag.category_id),
                                        ROUND_ATTR,
                                    );
                                    rounds.set(old_rounds);
                                    animate_reorder(
                                        previous,
                                        Some(&round_drag.round_id.to_string()),
                                        ROUND_ATTR,
                                    );
                                }
                            } else if let Some(index) = drop_round_index_at(
                                round_drag.x,
                                round_drag.y,
                                round_drag.category_id,
                                round_drag.round_id,
                            ) {
                                last_round_dissolve.set_value(false);
                                last_round_index.set_value(Some(index));
                                let previous = item_tops(
                                    &category_selector(round_drag.category_id),
                                    ROUND_ATTR,
                                );
                                let before = rounds.get_untracked();
                                rounds.update(|rounds| {
                                    move_round_to(rounds, round_drag.round_id, index);
                                });
                                if rounds.get_untracked() != before {
                                    animate_reorder(
                                        previous,
                                        Some(&round_drag.round_id.to_string()),
                                        ROUND_ATTR,
                                    );
                                }
                            }
                        }
                    }
                    preview_dragged_item(next);
                    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
                    {
                        let generation = crate::pages::list_reorder::reorder_generation();
                        crate::pages::list_reorder::queue_microtask(move || {
                            if crate::pages::list_reorder::reorder_generation() == generation
                                && let Some(drag) = drag.get_untracked()
                            {
                                preview_dragged_item(drag);
                            }
                        });
                    }
                }
            },
        );
        let up_listener = window_event_listener(
            leptos::ev::pointerup,
            move |event: leptos::ev::PointerEvent| {
                let Some(current) = drag.get_untracked() else {
                    return;
                };
                if event.pointer_id() != current.pointer_id() {
                    return;
                }
                drag.set(None);
                bump_reorder_generation();
                let category_id = match current {
                    ProgramDrag::Entry(drag) => drag.category_id,
                    ProgramDrag::Round(drag) => drag.category_id,
                };
                let finish_preview = || {
                    clear_item_shifts(&category_selector(category_id), ENTRY_ATTR);
                    clear_item_shifts(&category_selector(category_id), ROUND_ATTR);
                    drag_snapshot.set_value(None);
                };
                let restore_snapshot = || {
                    if let Some((old_items, old_rounds)) = drag_snapshot.get_value() {
                        items.set(old_items);
                        rounds.set(old_rounds);
                    }
                    finish_preview();
                };
                if !current.dragging() {
                    drag_snapshot.set_value(None);
                    return;
                }
                if let ProgramDrag::Round(round_drag) = current {
                    suppress_round_edit.set(true);
                    if drop_round_on_no_round(
                        event.client_x(),
                        event.client_y(),
                        round_drag.category_id,
                    ) || last_round_dissolve.get_value()
                    {
                        restore_snapshot();
                        let mut next_items = items.get_untracked();
                        let mut next_rounds = rounds.get_untracked();
                        dissolve_round(
                            &mut next_items,
                            &mut next_rounds,
                            round_drag.round_id,
                            round_drag.category_id,
                        );
                        items.set(next_items);
                        rounds.set(next_rounds);
                        save_category.run(round_drag.category_id);
                        return;
                    }
                    let Some(index) = drop_round_index_at(
                        event.client_x(),
                        event.client_y(),
                        round_drag.category_id,
                        round_drag.round_id,
                    )
                    .or_else(|| last_round_index.get_value()) else {
                        restore_snapshot();
                        return;
                    };
                    let mut category_id = None;
                    rounds.update(|rounds| {
                        category_id = move_round_to(rounds, round_drag.round_id, index);
                    });
                    finish_preview();
                    save_category.run(category_id);
                    return;
                }
                let ProgramDrag::Entry(current) = current else {
                    restore_snapshot();
                    return;
                };
                let Some(target) = drop_target_at(
                    event.client_x(),
                    event.client_y(),
                    current.category_id,
                    current.entry,
                )
                .or_else(|| last_entry_target.get_value()) else {
                    restore_snapshot();
                    return;
                };
                if target.new_round {
                    let category_id = current.category_id;
                    let entry = current.entry;
                    finish_preview();
                    leptos::task::spawn_local(async move {
                        match program_create_round(category_id, None).await {
                            Ok(round) => {
                                let round_id = round.id;
                                rounds.update(|rounds| rounds.push(round));
                                items.update(|items| {
                                    apply_drop(
                                        items,
                                        &rounds.get_untracked(),
                                        category_id,
                                        entry,
                                        Some(round_id),
                                        0,
                                    );
                                });
                                save_category.run(category_id);
                                rounds.update(|rounds| {
                                    drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                                });
                            }
                            Err(error) => {
                                save_error.set(Some(error.to_string()));
                                reload.run(());
                            }
                        }
                    });
                    return;
                }
                items.update(|items| {
                    apply_drop(
                        items,
                        &rounds.get_untracked(),
                        current.category_id,
                        current.entry,
                        target.round_id,
                        target.index,
                    );
                });
                finish_preview();
                save_category.run(current.category_id);
                rounds.update(|rounds| {
                    drop_empty_rounds(&items.get_untracked(), rounds, current.category_id);
                });
            },
        );
        let cancel_listener = window_event_listener(
            leptos::ev::pointercancel,
            move |event: leptos::ev::PointerEvent| {
                if drag
                    .get_untracked()
                    .is_some_and(|drag| drag.pointer_id() == event.pointer_id())
                {
                    let category_id = drag.get_untracked().map(|drag| match drag {
                        ProgramDrag::Entry(drag) => drag.category_id,
                        ProgramDrag::Round(drag) => drag.category_id,
                    });
                    drag.set(None);
                    bump_reorder_generation();
                    if let Some((old_items, old_rounds)) = drag_snapshot.get_value() {
                        items.set(old_items);
                        rounds.set(old_rounds);
                    }
                    if let Some(category_id) = category_id {
                        clear_item_shifts(&category_selector(category_id), ENTRY_ATTR);
                        clear_item_shifts(&category_selector(category_id), ROUND_ATTR);
                    }
                    drag_snapshot.set_value(None);
                }
            },
        );
        on_cleanup(move || {
            move_listener.remove();
            up_listener.remove();
            cancel_listener.remove();
        });
    }

    let on_move_round = Callback::new(move |(round_id, delta): (uuid::Uuid, i32)| {
        let mut category_id = None;
        let mut moved = false;
        let previous = rounds
            .get_untracked()
            .iter()
            .find(|round| round.id == round_id)
            .map(|round| item_tops(&category_selector(round.category_id), ROUND_ATTR))
            .unwrap_or_default();
        rounds.update(|rounds| {
            let Some(round) = rounds.iter().find(|round| round.id == round_id) else {
                return;
            };
            category_id = round.category_id;
            let Some(index) = category_round_ids(rounds, category_id)
                .iter()
                .position(|id| *id == round_id)
            else {
                return;
            };
            let target = index as i32 + delta;
            if target < 0 || target as usize >= category_round_ids(rounds, category_id).len() {
                return;
            }
            move_round_to(rounds, round_id, target as usize);
            moved = true;
        });
        if moved {
            animate_reorder(previous, None, ROUND_ATTR);
            save_category.run(category_id);
        }
    });
    let on_move_entry = Callback::new(move |(entry, delta): (ProgramEntryRef, i32)| {
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        let previous = item_tops(&category_selector(category_id), ENTRY_ATTR);
        let mut moved = false;
        items.update(|items| {
            moved = move_entry_by(items, &rounds.get_untracked(), entry, delta);
        });
        if moved {
            rounds.update(|rounds| {
                drop_empty_rounds(&items.get_untracked(), rounds, category_id);
            });
            animate_reorder(previous, None, ENTRY_ATTR);
            save_category.run(category_id);
        }
    });
    let placing = RwSignal::new(None::<ProgramEntryRef>);
    let on_place_entry = Callback::new(move |(entry, target): (ProgramEntryRef, PlaceTarget)| {
        placing.set(None);
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        match target {
            PlaceTarget::NewRound => {
                let previous = item_tops(&category_selector(category_id), ENTRY_ATTR);
                leptos::task::spawn_local(async move {
                    match program_create_round(category_id, None).await {
                        Ok(round) => {
                            let round_id = round.id;
                            rounds.update(|rounds| rounds.push(round));
                            items.update(|items| {
                                apply_drop(
                                    items,
                                    &rounds.get_untracked(),
                                    category_id,
                                    entry,
                                    Some(round_id),
                                    0,
                                );
                            });
                            rounds.update(|rounds| {
                                drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                            });
                            animate_reorder(previous, None, ENTRY_ATTR);
                            save_category.run(category_id);
                        }
                        Err(error) => {
                            save_error.set(Some(error.to_string()));
                            reload.run(());
                        }
                    }
                });
            }
            PlaceTarget::NoRound | PlaceTarget::Round(_) => {
                let round_id = match target {
                    PlaceTarget::Round(round_id) => Some(round_id),
                    _ => None,
                };
                let previous = item_tops(&category_selector(category_id), ENTRY_ATTR);
                let mut moved = false;
                items.update(|items| {
                    moved = place_entry(items, &rounds.get_untracked(), entry, round_id);
                });
                if moved {
                    rounds.update(|rounds| {
                        drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                    });
                    animate_reorder(previous, None, ENTRY_ATTR);
                    save_category.run(category_id);
                }
            }
        }
    });
    let on_open_place = Callback::new(move |entry: ProgramEntryRef| {
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        let unassigned = items.get_untracked().iter().any(|item| {
            let matches = match entry {
                ProgramEntryRef::Song(id) => item.id == id,
                ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
            };
            matches && item.round_id.is_none()
        });
        let has_rounds = rounds
            .get_untracked()
            .iter()
            .any(|round| round.category_id == category_id);
        if unassigned && !has_rounds {
            on_place_entry.run((entry, PlaceTarget::NewRound));
        } else {
            placing.set(Some(entry));
        }
    });
    provide_context(ProgramEntryActions {
        move_entry: on_move_entry,
        open_place: on_open_place,
        place_entry: on_place_entry,
    });
    provide_context(placing);

    let mut groups: Vec<(Option<crate::models::SongCategory>, String)> = categories
        .into_iter()
        .map(|category| (Some(category.clone()), category.name))
        .collect();
    groups.push((None, tr!("wishlist-uncategorized")));

    view! {
        <Show when=move || save_error.get().is_some()>
            <p class="form-error" role="alert">{move || save_error.get().unwrap_or_default()}</p>
        </Show>
        <section class="card wishlist-listing">
            <Show when=move || items.get().is_empty()>
                <p class="wishlist-empty" data-testid="program-empty">{move || tr!("program-empty")}</p>
            </Show>
            <super::entry::ProgramPlaceDialog items rounds/>
            <div
                class="wishlist-category-groups"
                class:is-pointer-dragging=move || drag.get().is_some_and(|drag| drag.dragging())
            >
                {groups
                    .into_iter()
                    .map(|(category, name)| {
                        let category_id = category.map(|category| category.id);
                        view! {
                            <ProgramCategory
                                category_id
                                name
                                items
                                rounds
                                on_move_round
                                reload
                            />
                        }
                    })
                    .collect_view()}
            </div>
        </section>
    }
}

#[component]
fn ProgramCategory(
    category_id: Option<uuid::Uuid>,
    name: String,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    reload: Callback<()>,
) -> impl IntoView {
    let entries = Memo::new(move |_| category_entries(&items.get(), category_id));
    let category_rounds = Memo::new(move |_| {
        let mut list: Vec<ProgramRound> = rounds
            .get()
            .into_iter()
            .filter(|round| round.category_id == category_id)
            .collect();
        list.sort_by_key(|round| round.position);
        list
    });
    let category_key = category_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string());

    view! {
        <section
            class="wishlist-category-group"
            data-program-category=category_key
            data-testid="program-category"
        >
            <div class="wishlist-category-header">
                <h3>{name}</h3>
                <span class="wishlist-category-count">{move || entries.get().len().to_string()}</span>
            </div>
            <For
                each=move || category_rounds.get()
                key=|round| round.id
                children=move |round| {
                    view! {
                        <ProgramRoundSection
                            category_id
                            round_id=Some(round.id)
                            items
                            rounds
                            on_move_round
                            on_layout_changed=reload
                        />
                    }
                }
            />
            <ProgramNewRoundDrop category_id/>
            <ProgramRoundSection
                category_id
                round_id=None
                items
                rounds
                on_move_round
                on_layout_changed=reload
            />
        </section>
    }
}

/// Read-only song or medley card, using the same layout as the wishlist.
#[component]
pub(super) fn ProgramEntryView(entry: ProgramEntryRef, songs: Vec<WishlistItem>) -> impl IntoView {
    match entry {
        ProgramEntryRef::Song(_) => {
            let song = songs.into_iter().next().unwrap_or_else(|| unreachable!());
            view! {
                <div class="wishlist-item-line">
                    <SongCardBody item=song/>
                </div>
            }
            .into_any()
        }
        ProgramEntryRef::Medley(_) => {
            let songs = RwSignal::new(songs);
            view! { <MedleyCardInner songs=songs.into()/> }.into_any()
        }
    }
}
