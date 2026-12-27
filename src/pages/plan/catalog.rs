use crate::models::{PlanEntry, ProgramEntryRef, WishlistItem};

pub(super) fn catalog_songs(
    reference: ProgramEntryRef,
    wishlist: &[WishlistItem],
    program: &[WishlistItem],
) -> Vec<WishlistItem> {
    let source = wishlist.iter().chain(program.iter());
    match reference {
        ProgramEntryRef::Song(id) => source.filter(|item| item.id == id).cloned().collect(),
        ProgramEntryRef::Medley(id) => {
            let mut songs: Vec<_> = source
                .filter(|item| item.medley_id == Some(id))
                .cloned()
                .collect();
            songs.sort_by_key(|item| item.medley_position);
            songs
        }
    }
}

pub(super) fn entry_in_program(
    entry: &PlanEntry,
    wishlist: &[WishlistItem],
    program: &[WishlistItem],
) -> bool {
    catalog_songs(entry.kind, wishlist, program)
        .first()
        .is_some_and(|item| item.program_position.is_some())
}

pub(super) fn entry_plan_only(
    entry: &PlanEntry,
    wishlist: &[WishlistItem],
    program: &[WishlistItem],
) -> bool {
    catalog_songs(entry.kind, wishlist, program)
        .first()
        .is_some_and(|item| item.plan_only)
}

pub(super) fn detail_href(reference: ProgramEntryRef) -> String {
    match reference {
        ProgramEntryRef::Song(id) => format!("/wishlist/song/{id}?from=plan"),
        ProgramEntryRef::Medley(id) => format!("/wishlist/medley/{id}?from=plan"),
    }
}
