use super::{
    api::{plan_move_entry, plan_remove_entry},
    entry::{entry_plan_only, section_entries},
};
use crate::{
    components::drag_drop::{DragItem, DropTarget, animate_reorder, item_tops},
    models::{PlanEntry, PlanSection, WishlistItem},
};
use leptos::prelude::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlanDrag(pub uuid::Uuid);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlanTarget {
    Section(PlanSection),
    Remove,
}

impl DropTarget for PlanTarget {
    fn drop_key(&self) -> String {
        match self {
            Self::Section(section) => section.as_str().to_string(),
            Self::Remove => "remove".to_string(),
        }
    }
}

impl DragItem for PlanDrag {
    type Target = PlanTarget;

    fn key(&self) -> String {
        self.0.to_string()
    }

    fn decode_target(value: &str) -> Option<Self::Target> {
        match value {
            "preparing" => Some(PlanTarget::Section(PlanSection::Preparing)),
            "next" => Some(PlanTarget::Section(PlanSection::Next)),
            "repeat" => Some(PlanTarget::Section(PlanSection::Repeat)),
            "remove" => Some(PlanTarget::Remove),
            _ => None,
        }
    }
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
    let previous = item_tops();
    queue
        .entries
        .update(|entries| apply_local_move(entries, entry_id, section, index));
    animate_reorder(previous, None);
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

pub(super) fn apply_local_move(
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

#[cfg(test)]
mod tests {
    use super::{PlanDrag, PlanTarget, apply_local_move};
    use crate::components::drag_drop::{DragItem, DropTarget};
    use crate::models::{PlanEntry, PlanSection, ProgramEntryRef};

    #[test]
    fn plan_target_keys_round_trip() {
        for target in [
            PlanTarget::Section(PlanSection::Preparing),
            PlanTarget::Section(PlanSection::Next),
            PlanTarget::Section(PlanSection::Repeat),
            PlanTarget::Remove,
        ] {
            assert_eq!(PlanDrag::decode_target(&target.drop_key()), Some(target));
        }
        assert!(PlanDrag(uuid::Uuid::nil()).accepts(&PlanTarget::Remove));
    }

    fn entry(id: u128, section: PlanSection, position: i32) -> PlanEntry {
        PlanEntry {
            id: uuid::Uuid::from_u128(id),
            kind: ProgramEntryRef::Song(uuid::Uuid::from_u128(id)),
            section,
            position,
            note: None,
        }
    }

    #[test]
    fn apply_local_move_reorders_within_and_across_sections() {
        let mut entries = vec![
            entry(1, PlanSection::Preparing, 0),
            entry(2, PlanSection::Preparing, 1),
            entry(3, PlanSection::Next, 0),
        ];

        apply_local_move(
            &mut entries,
            uuid::Uuid::from_u128(1),
            PlanSection::Preparing,
            1,
        );
        let mut preparing: Vec<_> = entries
            .iter()
            .filter(|item| item.section == PlanSection::Preparing)
            .map(|item| (item.position, item.id.as_u128()))
            .collect();
        preparing.sort_unstable();
        assert_eq!(preparing, vec![(0, 2), (1, 1)]);

        apply_local_move(&mut entries, uuid::Uuid::from_u128(1), PlanSection::Next, 0);
        let mut next: Vec<_> = entries
            .iter()
            .filter(|item| item.section == PlanSection::Next)
            .map(|item| (item.position, item.id.as_u128()))
            .collect();
        next.sort_unstable();
        assert_eq!(next, vec![(0, 1), (1, 3)]);
        assert_eq!(
            entries
                .iter()
                .find(|item| item.id == uuid::Uuid::from_u128(2))
                .map(|item| item.position),
            Some(0)
        );
    }
}
