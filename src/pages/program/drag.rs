use super::api::program_create_round;
#[cfg(feature = "hydrate")]
use super::layout::move_round_to;
use super::layout::{apply_drop, dissolve_round, drop_empty_rounds};
#[cfg(feature = "hydrate")]
use crate::pages::drag_session::listen_pointer_drag;
#[cfg(feature = "hydrate")]
use crate::pages::list_reorder::{
    animate_reorder, bump_reorder_generation, clear_item_shifts, update_dragged_preview,
};
use crate::{
    models::{ProgramEntryRef, ProgramRound, WishlistItem},
    pages::{
        drag_session::{PointerDrag, can_start_drag, start_item_drag},
        list_reorder::{grab_offset, item_tops},
    },
};
use leptos::prelude::*;

pub(super) const ENTRY_ATTR: &str = "data-program-entry";
pub(super) const ROUND_ATTR: &str = "data-program-round";

/// What is being dragged on the program board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ProgramDragKind {
    Entry {
        entry: ProgramEntryRef,
        category_id: Option<uuid::Uuid>,
    },
    Round {
        round_id: uuid::Uuid,
        category_id: Option<uuid::Uuid>,
    },
}

pub(super) type ProgramDrag = PointerDrag<ProgramDragKind>;

impl ProgramDragKind {
    #[cfg(feature = "hydrate")]
    pub(super) fn category_id(self) -> Option<uuid::Uuid> {
        match self {
            Self::Entry { category_id, .. } | Self::Round { category_id, .. } => category_id,
        }
    }
}

/// Drop target under the pointer: the round (`None` = "no round") and the insert index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DropTarget {
    pub(super) round_id: Option<uuid::Uuid>,
    pub(super) index: usize,
    pub(super) new_round: bool,
}

pub(super) fn entry_key(entry: ProgramEntryRef) -> String {
    match entry {
        ProgramEntryRef::Song(id) => format!("song-{id}"),
        ProgramEntryRef::Medley(id) => format!("medley-{id}"),
    }
}

pub(super) fn category_key(category_id: Option<uuid::Uuid>) -> String {
    category_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string())
}

pub(super) fn round_key(round_id: Option<uuid::Uuid>) -> String {
    round_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string())
}

pub(super) fn category_selector(category_id: Option<uuid::Uuid>) -> String {
    format!(
        "[data-testid=\"program-category\"][data-program-category=\"{}\"]",
        category_key(category_id)
    )
}

/// Keeps the dragged song, medley or round under the pointer after the list moves.
#[cfg(feature = "hydrate")]
pub(super) fn preview_dragged_item(drag: ProgramDrag) {
    if !drag.dragging {
        return;
    }
    match drag.payload {
        ProgramDragKind::Entry { entry, .. } => update_dragged_preview(
            ENTRY_ATTR,
            &entry_key(entry),
            drag.x,
            drag.y,
            drag.grab_x,
            drag.grab_y,
            true,
        ),
        ProgramDragKind::Round { round_id, .. } => update_dragged_preview(
            ROUND_ATTR,
            &round_id.to_string(),
            drag.x,
            drag.y,
            drag.grab_x,
            drag.grab_y,
            true,
        ),
    }
}

pub(super) fn start_entry_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    entry: ProgramEntryRef,
    category_id: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    start_item_drag(
        drag,
        ProgramDragKind::Entry { entry, category_id },
        ENTRY_ATTR,
        &entry_key(entry),
        event,
    );
}

pub(super) fn start_round_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    suppress_round_edit: RwSignal<bool>,
    round_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    if !can_start_drag(event) {
        return;
    }
    suppress_round_edit.set(false);
    drag.set(Some(PointerDrag::begin(
        ProgramDragKind::Round {
            round_id,
            category_id,
        },
        event,
        grab_offset(
            ROUND_ATTR,
            &round_id.to_string(),
            event.client_x(),
            event.client_y(),
        ),
        false,
    )));
}

/// Finds the round area under the pointer and the index where the entry would land.
pub(super) fn drop_target_at(
    x: i32,
    y: i32,
    category_id: Option<uuid::Uuid>,
    dragged: ProgramEntryRef,
) -> Option<DropTarget> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let category_key = category_key(category_id);
        let element = document.element_from_point(x as f32, y as f32)?;
        if element
            .closest(&format!(
                "[data-program-new-round][data-program-category=\"{category_key}\"]"
            ))
            .ok()
            .flatten()
            .is_some()
        {
            return Some(DropTarget {
                round_id: None,
                index: 0,
                new_round: true,
            });
        }
        let area = match element
            .closest(&format!(
                "[data-program-round][data-program-category=\"{category_key}\"]"
            ))
            .ok()
            .flatten()
        {
            Some(area) => area,
            None => nearest_round(&element, &category_key, y)?,
        };
        let round_id = area
            .get_attribute("data-program-round")
            .filter(|value| value != "none")
            .and_then(|value| uuid::Uuid::parse_str(&value).ok());
        let list = area
            .query_selector(".program-round-entries")
            .ok()
            .flatten()?;
        Some(DropTarget {
            round_id,
            index: crate::pages::list_reorder::insert_index_in(
                &list,
                ENTRY_ATTR,
                y,
                Some(&entry_key(dragged)),
            ),
            new_round: false,
        })
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id, dragged);
        None
    }
}

/// Round in the same category whose vertical span is closest to the pointer.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn nearest_round(
    element: &web_sys::Element,
    category_key: &str,
    y: i32,
) -> Option<web_sys::Element> {
    use wasm_bindgen::JsCast;

    let category = element
        .closest(&format!(
            "[data-testid=\"program-category\"][data-program-category=\"{category_key}\"]"
        ))
        .ok()
        .flatten()?;
    let mut best: Option<(i32, web_sys::Element)> = None;
    let mut child = category.first_element_child();
    while let Some(round) = child {
        child = round.next_element_sibling();
        if !round.has_attribute(ROUND_ATTR) {
            continue;
        }
        let Some(section) = round.dyn_ref::<web_sys::HtmlElement>() else {
            continue;
        };
        let bounds = section.get_bounding_client_rect();
        let top = bounds.top() as i32;
        let bottom = bounds.bottom() as i32;
        let distance = if y < top {
            top - y
        } else if y > bottom {
            y - bottom
        } else {
            0
        };
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((distance, round));
        }
    }
    best.map(|(_, round)| round)
}

/// True when the pointer is over the "no round" area of the same category.
pub(super) fn drop_round_on_no_round(x: i32, y: i32, category_id: Option<uuid::Uuid>) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return false;
        };
        let Some(element) = document.element_from_point(x as f32, y as f32) else {
            return false;
        };
        let category_key = category_key(category_id);
        element
            .closest(&format!(
                "[data-program-round=\"none\"][data-program-category=\"{category_key}\"]"
            ))
            .ok()
            .flatten()
            .is_some()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id);
        false
    }
}

/// Index where the dragged round would land in its category.
#[cfg(feature = "hydrate")]
fn drop_round_index_at(
    x: i32,
    y: i32,
    category_id: Option<uuid::Uuid>,
    dragged: uuid::Uuid,
) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let category_key = category_key(category_id);
        let element = document.element_from_point(x as f32, y as f32)?;
        let category = element
            .closest(&format!(
                "[data-program-category=\"{category_key}\"][data-testid=\"program-category\"]"
            ))
            .ok()
            .flatten()?;
        Some(round_insert_index(&category, y, dragged))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id, dragged);
        None
    }
}

/// Like `insert_index_in`, but ignores the "no round" area.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn round_insert_index(category: &web_sys::Element, y: i32, dragged: uuid::Uuid) -> usize {
    let dragged = dragged.to_string();
    crate::pages::list_reorder::insert_index_where(category, ROUND_ATTR, y, |round_id| {
        round_id != "none" && round_id != dragged
    })
}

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
        let last_entry_target = StoredValue::new(None::<DropTarget>);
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

pub(super) fn create_round_with_entry(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    category_id: Option<uuid::Uuid>,
    entry: ProgramEntryRef,
    save_category: Callback<Option<uuid::Uuid>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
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
                commit_entry_change(items, rounds, category_id, previous, save_category);
            }
            Err(error) => {
                save_error.set(Some(error.to_string()));
                reload.run(());
            }
        }
    });
}

pub(super) fn commit_entry_change(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    category_id: Option<uuid::Uuid>,
    previous: Vec<(String, f64)>,
    save_category: Callback<Option<uuid::Uuid>>,
) {
    rounds.update(|rounds| {
        drop_empty_rounds(&items.get_untracked(), rounds, category_id);
    });
    crate::pages::list_reorder::animate_reorder(previous, None, ENTRY_ATTR);
    save_category.run(category_id);
}
