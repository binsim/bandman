use crate::models::{PlanEntry, PlanSection, ProgramEntryRef, WishlistItem};

pub(super) fn section_entries(entries: &[PlanEntry], section: PlanSection) -> Vec<PlanEntry> {
    let mut items: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == section)
        .cloned()
        .collect();
    items.sort_by_key(|entry| (entry.position, entry.id));
    items
}

pub(super) fn section_index(entries: &[PlanEntry], entry_id: uuid::Uuid) -> Option<usize> {
    let entry = entries.iter().find(|item| item.id == entry_id)?;
    section_entries(entries, entry.section)
        .iter()
        .position(|item| item.id == entry_id)
}

pub(super) fn catalog_songs(
    reference: ProgramEntryRef,
    catalog: &[WishlistItem],
) -> Vec<WishlistItem> {
    match reference {
        ProgramEntryRef::Song(id) => catalog
            .iter()
            .filter(|item| item.id == id)
            .cloned()
            .collect(),
        ProgramEntryRef::Medley(id) => {
            let mut songs: Vec<_> = catalog
                .iter()
                .filter(|item| item.medley_id == Some(id))
                .cloned()
                .collect();
            songs.sort_by_key(|item| item.medley_position);
            songs
        }
    }
}

fn catalog_song<'a>(entry: &PlanEntry, catalog: &'a [WishlistItem]) -> Option<&'a WishlistItem> {
    match entry.kind {
        ProgramEntryRef::Song(id) => catalog.iter().find(|item| item.id == id),
        ProgramEntryRef::Medley(id) => catalog.iter().find(|item| item.medley_id == Some(id)),
    }
}

pub(super) fn entry_in_program(entry: &PlanEntry, catalog: &[WishlistItem]) -> bool {
    catalog_song(entry, catalog).is_some_and(|item| item.program_position.is_some())
}

pub(super) fn entry_plan_only(entry: &PlanEntry, catalog: &[WishlistItem]) -> bool {
    catalog_song(entry, catalog).is_some_and(|item| item.plan_only)
}

pub(super) fn entry_title(entry: &PlanEntry, catalog: &[WishlistItem]) -> String {
    catalog_song(entry, catalog)
        .map(|item| {
            item.medley_name
                .clone()
                .unwrap_or_else(|| item.title.clone())
        })
        .unwrap_or_default()
}

pub(super) fn detail_href(reference: ProgramEntryRef) -> String {
    match reference {
        ProgramEntryRef::Song(id) => format!("/wishlist/song/{id}?from=plan"),
        ProgramEntryRef::Medley(id) => format!("/wishlist/medley/{id}?from=plan"),
    }
}
