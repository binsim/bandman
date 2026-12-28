use crate::models::{PlanEntry, ProgramEntryRef, WishlistItem};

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

pub(super) fn entry_in_program(entry: &PlanEntry, catalog: &[WishlistItem]) -> bool {
    catalog_songs(entry.kind, catalog)
        .first()
        .is_some_and(|item| item.program_position.is_some())
}

pub(super) fn entry_plan_only(entry: &PlanEntry, catalog: &[WishlistItem]) -> bool {
    catalog_songs(entry.kind, catalog)
        .first()
        .is_some_and(|item| item.plan_only)
}

pub(super) fn detail_href(reference: ProgramEntryRef) -> String {
    match reference {
        ProgramEntryRef::Song(id) => format!("/wishlist/song/{id}?from=plan"),
        ProgramEntryRef::Medley(id) => format!("/wishlist/medley/{id}?from=plan"),
    }
}
