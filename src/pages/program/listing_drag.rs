#[cfg(feature = "hydrate")]
use super::drag::ENTRY_ATTR;
use super::drag::ProgramDrag;
#[cfg(feature = "hydrate")]
use super::drag::entry_key;
#[cfg(feature = "hydrate")]
use super::drag::{
    ProgramDragKind, drop_round_index_at, drop_round_on_no_round, drop_target_at,
    preview_dragged_item,
};
use super::layout::dissolve_round;
#[cfg(feature = "hydrate")]
use super::{
    drag::{ROUND_ATTR, category_selector},
    layout::{apply_drop, drop_empty_rounds, move_round_to},
    listing::create_round_with_entry,
};
use crate::models::{ProgramRound, WishlistItem};
#[cfg(feature = "hydrate")]
use crate::pages::drag_session::listen_pointer_drag;
#[cfg(feature = "hydrate")]
use crate::pages::list_reorder::{
    animate_reorder, bump_reorder_generation, clear_item_shifts, item_tops,
};
use leptos::prelude::*;

pub(super) fn install_program_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    suppress_round_edit: RwSignal<bool>,
    save_category: Callback<Option<uuid::Uuid>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
    #[cfg(feature = "hydrate")]
    {
        let drag_snapshot = StoredValue::new(None::<(Vec<WishlistItem>, Vec<ProgramRound>)>);
        let last_entry_target = StoredValue::new(None::<super::drag::DropTarget>);
        let last_round_index = StoredValue::new(None::<usize>);
        let last_round_dissolve = StoredValue::new(false);
        listen_pointer_drag(
            drag,
            true,
            move |next| {
                if drag_snapshot.get_value().is_none() {
                    drag_snapshot.set_value(Some((items.get_untracked(), rounds.get_untracked())));
                    last_entry_target.set_value(None);
                    last_round_index.set_value(None);
                    last_round_dissolve.set_value(false);
                }
                match next.payload {
                    ProgramDragKind::Entry { entry, category_id } => {
                        if let Some(target) = drop_target_at(next.x, next.y, category_id, entry) {
                            last_entry_target.set_value(Some(target));
                            if !target.new_round {
                                let previous =
                                    item_tops(&category_selector(category_id), ENTRY_ATTR);
                                let before = items.get_untracked();
                                items.update(|items| {
                                    apply_drop(
                                        items,
                                        &rounds.get_untracked(),
                                        category_id,
                                        entry,
                                        target.round_id,
                                        target.index,
                                    );
                                });
                                if items.get_untracked() != before {
                                    animate_reorder(previous, Some(&entry_key(entry)), ENTRY_ATTR);
                                }
                            }
                        }
                    }
                    ProgramDragKind::Round {
                        round_id,
                        category_id,
                    } => {
                        if drop_round_on_no_round(next.x, next.y, category_id) {
                            last_round_dissolve.set_value(true);
                            if let Some((_, old_rounds)) = drag_snapshot.get_value()
                                && rounds.get_untracked() != old_rounds
                            {
                                let previous =
                                    item_tops(&category_selector(category_id), ROUND_ATTR);
                                rounds.set(old_rounds);
                                animate_reorder(previous, Some(&round_id.to_string()), ROUND_ATTR);
                            }
                        } else if let Some(index) =
                            drop_round_index_at(next.x, next.y, category_id, round_id)
                        {
                            last_round_dissolve.set_value(false);
                            last_round_index.set_value(Some(index));
                            let previous = item_tops(&category_selector(category_id), ROUND_ATTR);
                            let before = rounds.get_untracked();
                            rounds.update(|rounds| {
                                move_round_to(rounds, round_id, index);
                            });
                            if rounds.get_untracked() != before {
                                animate_reorder(previous, Some(&round_id.to_string()), ROUND_ATTR);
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
            },
            move |current, x, y| {
                bump_reorder_generation();
                let category_id = current.payload.category_id();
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
                if !current.dragging {
                    drag_snapshot.set_value(None);
                    return;
                }
                match current.payload {
                    ProgramDragKind::Round {
                        round_id,
                        category_id,
                    } => {
                        suppress_round_edit.set(true);
                        if drop_round_on_no_round(x, y, category_id)
                            || last_round_dissolve.get_value()
                        {
                            restore_snapshot();
                            dissolve_and_save(items, rounds, round_id, category_id, save_category);
                            return;
                        }
                        let Some(index) = drop_round_index_at(x, y, category_id, round_id)
                            .or_else(|| last_round_index.get_value())
                        else {
                            restore_snapshot();
                            return;
                        };
                        let mut category_id = None;
                        rounds.update(|rounds| {
                            category_id = move_round_to(rounds, round_id, index);
                        });
                        finish_preview();
                        save_category.run(category_id);
                    }
                    ProgramDragKind::Entry { entry, category_id } => {
                        let Some(target) = drop_target_at(x, y, category_id, entry)
                            .or_else(|| last_entry_target.get_value())
                        else {
                            restore_snapshot();
                            return;
                        };
                        if target.new_round {
                            finish_preview();
                            create_round_with_entry(
                                items,
                                rounds,
                                category_id,
                                entry,
                                save_category,
                                save_error,
                                reload,
                            );
                            return;
                        }
                        items.update(|items| {
                            apply_drop(
                                items,
                                &rounds.get_untracked(),
                                category_id,
                                entry,
                                target.round_id,
                                target.index,
                            );
                        });
                        finish_preview();
                        save_category.run(category_id);
                        rounds.update(|rounds| {
                            drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                        });
                    }
                }
            },
            move |current| {
                bump_reorder_generation();
                if let Some((old_items, old_rounds)) = drag_snapshot.get_value() {
                    items.set(old_items);
                    rounds.set(old_rounds);
                }
                let category_id = current.payload.category_id();
                clear_item_shifts(&category_selector(category_id), ENTRY_ATTR);
                clear_item_shifts(&category_selector(category_id), ROUND_ATTR);
                drag_snapshot.set_value(None);
            },
        );
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (
            drag,
            items,
            rounds,
            suppress_round_edit,
            save_category,
            save_error,
            reload,
        );
    }
}

pub(super) fn dissolve_and_save(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    round_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
    save_category: Callback<Option<uuid::Uuid>>,
) {
    let mut next_items = items.get_untracked();
    let mut next_rounds = rounds.get_untracked();
    dissolve_round(&mut next_items, &mut next_rounds, round_id, category_id);
    items.set(next_items);
    rounds.set(next_rounds);
    save_category.run(category_id);
}
