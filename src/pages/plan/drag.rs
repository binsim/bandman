use super::{
    api::{plan_move_entry, plan_remove_entry},
    entry::{entry_plan_only, section_entries},
};
use crate::pages::drag_session::{PointerDrag, start_item_drag};
use crate::{
    models::{PlanEntry, PlanSection, WishlistItem},
    pages::list_reorder::{animate_reorder, item_tops},
};
use leptos::prelude::*;
use std::collections::VecDeque;

pub(super) const ENTRY_ATTR: &str = "data-plan-entry";

pub(super) type PlanDrag = PointerDrag<uuid::Uuid>;

pub(super) fn start_entry_drag(
    drag: RwSignal<Option<PlanDrag>>,
    entry_id: uuid::Uuid,
    event: &leptos::ev::PointerEvent,
) {
    start_item_drag(drag, entry_id, ENTRY_ATTR, &entry_id.to_string(), event);
}

/// Whether the pointer is over the remove drop zone.
#[cfg(feature = "hydrate")]
pub(super) fn over_remove_target(x: i32, y: i32) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return false;
        };
        let Some(target) = document
            .query_selector("[data-plan-remove]")
            .ok()
            .flatten()
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return false;
        };
        let bounds = target.get_bounding_client_rect();
        if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return false;
        }
        let x = f64::from(x);
        let y = f64::from(y);
        x >= bounds.left() && x <= bounds.right() && y >= bounds.top() && y <= bounds.bottom()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y);
        false
    }
}

#[cfg(feature = "hydrate")]
pub(super) fn drop_target_at(
    x: i32,
    y: i32,
    dragged: uuid::Uuid,
) -> Option<(crate::models::PlanSection, usize)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let element = document.element_from_point(x as f32, y as f32)?;
        let section_el = element
            .closest("[data-plan-section]")
            .ok()
            .flatten()
            .or_else(|| nearest_section(&document, x, y))?;
        let section_name = section_el.get_attribute("data-plan-section")?;
        let section: crate::models::PlanSection = section_name.parse().ok()?;
        let list = section_el.query_selector(".plan-section-entries").ok()??;
        let index = crate::pages::list_reorder::insert_index_in(
            &list,
            ENTRY_ATTR,
            y,
            Some(&dragged.to_string()),
        );
        Some((section, index))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, dragged);
        None
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn nearest_section(document: &web_sys::Document, x: i32, y: i32) -> Option<web_sys::Element> {
    use wasm_bindgen::JsCast;

    let board = document.query_selector(".plan-board").ok().flatten()?;
    let board_html = board.dyn_ref::<web_sys::HtmlElement>()?;
    if !contains_point(&board_html.get_bounding_client_rect(), x, y) {
        return None;
    }
    let mut best: Option<(i32, web_sys::Element)> = None;
    let mut child = board.first_element_child();
    while let Some(section) = child {
        child = section.next_element_sibling();
        if !section.has_attribute("data-plan-section") {
            continue;
        }
        let Some(html) = section.dyn_ref::<web_sys::HtmlElement>() else {
            continue;
        };
        let distance = distance_to_rect(&html.get_bounding_client_rect(), x, y);
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((distance, section));
        }
    }
    best.map(|(_, section)| section)
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn contains_point(bounds: &web_sys::DomRect, x: i32, y: i32) -> bool {
    let x = f64::from(x);
    let y = f64::from(y);
    x >= bounds.left() && x <= bounds.right() && y >= bounds.top() && y <= bounds.bottom()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn distance_to_rect(bounds: &web_sys::DomRect, x: i32, y: i32) -> i32 {
    axis_distance(x, bounds.left() as i32, bounds.right() as i32)
        + axis_distance(y, bounds.top() as i32, bounds.bottom() as i32)
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn axis_distance(value: i32, start: i32, end: i32) -> i32 {
    if value < start {
        start - value
    } else if value > end {
        value - end
    } else {
        0
    }
}

#[cfg(feature = "hydrate")]
pub(super) fn preview_dragged_item(drag: PlanDrag) {
    if !drag.dragging {
        return;
    }
    crate::pages::list_reorder::update_dragged_preview(
        ENTRY_ATTR,
        &drag.payload.to_string(),
        drag.x,
        drag.y,
        drag.grab_x,
        drag.grab_y,
        true,
    );
}

#[derive(Clone, Copy)]
pub(super) struct PlanMoveQueue {
    entries: RwSignal<Vec<PlanEntry>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
    pending: StoredValue<VecDeque<(uuid::Uuid, PlanSection, Option<uuid::Uuid>)>>,
    saving: RwSignal<bool>,
    reload_after: RwSignal<bool>,
}

pub(super) fn create_move_queue(
    entries: RwSignal<Vec<PlanEntry>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) -> PlanMoveQueue {
    PlanMoveQueue {
        entries,
        save_error,
        reload,
        pending: StoredValue::new(VecDeque::new()),
        saving: RwSignal::new(false),
        reload_after: RwSignal::new(false),
    }
}

pub(super) fn reload_when_idle(queue: PlanMoveQueue) {
    if queue.saving.get_untracked() || queue.pending.with_value(|pending| !pending.is_empty()) {
        queue.reload_after.set(true);
        return;
    }
    queue.reload.run(());
}

pub(super) fn persist_move(
    queue: PlanMoveQueue,
    entry_id: uuid::Uuid,
    section: PlanSection,
    index: usize,
) {
    let before_id = section_entries(&queue.entries.get_untracked(), section)
        .into_iter()
        .map(|entry| entry.id)
        .filter(|id| *id != entry_id)
        .nth(index);
    let previous = item_tops(".plan-board", ENTRY_ATTR);
    queue
        .entries
        .update(|entries| apply_local_move(entries, entry_id, section, index));
    animate_reorder(previous, None, ENTRY_ATTR);
    queue.save_error.set(None);
    queue
        .pending
        .update_value(|pending| pending.push_back((entry_id, section, before_id)));
    flush_moves(queue);
}

fn flush_moves(queue: PlanMoveQueue) {
    if queue.saving.get_untracked() {
        return;
    }
    let Some((entry_id, section, before_id)) = queue
        .pending
        .try_update_value(|pending| pending.pop_front())
        .flatten()
    else {
        return;
    };
    queue.saving.set(true);
    leptos::task::spawn_local(async move {
        if let Err(error) = plan_move_entry(entry_id, section, before_id).await {
            queue.save_error.set(Some(error.to_string()));
            queue.reload.run(());
            queue.pending.update_value(|pending| pending.clear());
        }
        queue.saving.set(false);
        if queue.pending.with_value(|pending| pending.is_empty())
            && queue.reload_after.get_untracked()
        {
            queue.reload_after.set(false);
            queue.reload.run(());
        }
        flush_moves(queue);
    });
}

#[cfg(feature = "hydrate")]
pub(super) fn install_plan_drag(
    drag: RwSignal<Option<PlanDrag>>,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    save_error: RwSignal<Option<String>>,
    leaving: RwSignal<Option<uuid::Uuid>>,
    reload: Callback<()>,
    queue: PlanMoveQueue,
) {
    use crate::pages::drag_session::listen_pointer_drag;

    let snapshot = StoredValue::new(None::<Vec<PlanEntry>>);
    let remove_hot = RwSignal::new(false);
    let drop_section = expect_context::<RwSignal<Option<PlanSection>>>();
    provide_context(remove_hot);
    let persist_remove = move |entry_id: uuid::Uuid| {
        request_remove(entry_id, entries, catalog, leaving, save_error, reload);
    };
    listen_pointer_drag(
        drag,
        true,
        move |next| {
            if snapshot.get_value().is_none() {
                snapshot.set_value(Some(entries.get_untracked()));
            }
            if over_remove_target(next.x, next.y) {
                remove_hot.set(true);
                drop_section.set(None);
                if snapshot
                    .get_value()
                    .is_some_and(|previous| entries.get_untracked() != previous)
                {
                    restore_drag_preview(entries, snapshot, Some(next.payload));
                }
            } else {
                remove_hot.set(false);
                if let Some((section, index)) = drop_target_at(next.x, next.y, next.payload) {
                    drop_section.set(Some(section));
                    let previous = item_tops(".plan-board", ENTRY_ATTR);
                    let before = entries.get_untracked();
                    entries
                        .update(|entries| apply_local_move(entries, next.payload, section, index));
                    if entries.get_untracked() != before {
                        animate_reorder(previous, Some(&next.payload.to_string()), ENTRY_ATTR);
                    }
                } else {
                    drop_section.set(None);
                    if snapshot
                        .get_value()
                        .is_some_and(|previous| entries.get_untracked() != previous)
                    {
                        restore_drag_preview(entries, snapshot, Some(next.payload));
                    }
                }
            }
            preview_dragged_item(next);
        },
        move |current, x, y| {
            if !current.dragging {
                snapshot.set_value(None);
                remove_hot.set(false);
                drop_section.set(None);
                return;
            }
            if remove_hot.get_untracked() || over_remove_target(x, y) {
                restore_drag_preview(entries, snapshot, None);
                persist_remove(current.payload);
            } else if let Some((section, index)) = drop_target_at(x, y, current.payload) {
                let unchanged = snapshot
                    .get_value()
                    .is_some_and(|previous| previous == entries.get_untracked());
                if unchanged {
                    restore_drag_preview(entries, snapshot, None);
                } else {
                    persist_move(queue, current.payload, section, index);
                }
            } else {
                restore_drag_preview(entries, snapshot, None);
            }
            snapshot.set_value(None);
            remove_hot.set(false);
            drop_section.set(None);
        },
        move |_| {
            restore_drag_preview(entries, snapshot, None);
            snapshot.set_value(None);
            remove_hot.set(false);
            drop_section.set(None);
        },
    );
}

#[cfg(not(feature = "hydrate"))]
pub(super) fn install_plan_drag(
    _drag: RwSignal<Option<PlanDrag>>,
    _entries: RwSignal<Vec<PlanEntry>>,
    _catalog: RwSignal<Vec<WishlistItem>>,
    _save_error: RwSignal<Option<String>>,
    _leaving: RwSignal<Option<uuid::Uuid>>,
    _reload: Callback<()>,
    _queue: PlanMoveQueue,
) {
}

#[cfg(feature = "hydrate")]
fn restore_drag_preview(
    entries: RwSignal<Vec<PlanEntry>>,
    snapshot: StoredValue<Option<Vec<PlanEntry>>>,
    dragging: Option<uuid::Uuid>,
) {
    let Some(previous_entries) = snapshot.get_value() else {
        return;
    };
    let previous = item_tops(".plan-board", ENTRY_ATTR);
    if entries.get_untracked() != previous_entries {
        entries.set(previous_entries);
    }
    let dragging = dragging.map(|entry_id| entry_id.to_string());
    animate_reorder(previous, dragging.as_deref(), ENTRY_ATTR);
}

fn reindex_section(entries: &mut [PlanEntry], section: PlanSection) {
    let mut ids: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == section)
        .map(|entry| (entry.position, entry.id))
        .collect();
    ids.sort_by_key(|(position, id)| (*position, *id));
    for (position, (_, id)) in ids.into_iter().enumerate() {
        if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
            entry.position = position as i32;
        }
    }
}

fn apply_local_move(
    entries: &mut Vec<PlanEntry>,
    entry_id: uuid::Uuid,
    section: PlanSection,
    index: usize,
) {
    let Some(position) = entries.iter().position(|entry| entry.id == entry_id) else {
        return;
    };
    let from = entries[position].section;
    let mut entry = entries.remove(position);
    entry.section = section;
    let mut target: Vec<_> = section_entries(entries, section)
        .into_iter()
        .map(|item| item.id)
        .collect();
    let index = index.min(target.len());
    target.insert(index, entry_id);
    entries.push(entry);
    for item in entries.iter_mut() {
        if item.section == section
            && let Some(position) = target.iter().position(|id| *id == item.id)
        {
            item.position = position as i32;
        }
    }
    if from != section {
        reindex_section(entries, from);
    }
}

pub(super) fn request_remove(
    entry_id: uuid::Uuid,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    leaving: RwSignal<Option<uuid::Uuid>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
    let plan_only = entries
        .get_untracked()
        .into_iter()
        .find(|entry| entry.id == entry_id)
        .is_some_and(|entry| entry_plan_only(&entry, &catalog.get_untracked()));
    if plan_only {
        leaving.set(Some(entry_id));
        return;
    }
    entries.update(|entries| {
        let section = entries
            .iter()
            .find(|entry| entry.id == entry_id)
            .map(|entry| entry.section);
        entries.retain(|entry| entry.id != entry_id);
        if let Some(section) = section {
            reindex_section(entries, section);
        }
    });
    save_error.set(None);
    leptos::task::spawn_local(async move {
        if let Err(error) = plan_remove_entry(entry_id).await {
            save_error.set(Some(error.to_string()));
            reload.run(());
        }
    });
}
