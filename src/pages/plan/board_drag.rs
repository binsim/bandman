use super::{
    api::plan_move_entry,
    board::apply_local_move,
    catalog::section_entries,
    drag::{ENTRY_ATTR, PlanDrag},
};
use crate::{
    models::{PlanEntry, PlanSection, WishlistItem},
    pages::list_reorder::{animate_reorder, item_tops},
};
use leptos::prelude::*;
use std::collections::VecDeque;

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
    use super::drag::{drop_target_at, over_remove_target, preview_dragged_item};
    use crate::pages::drag_session::listen_pointer_drag;

    let snapshot = StoredValue::new(None::<Vec<PlanEntry>>);
    let remove_hot = RwSignal::new(false);
    let drop_section = expect_context::<RwSignal<Option<PlanSection>>>();
    provide_context(remove_hot);
    let persist_remove = move |entry_id: uuid::Uuid| {
        super::board::request_remove(entry_id, entries, catalog, leaving, save_error, reload);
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
