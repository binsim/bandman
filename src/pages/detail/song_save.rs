use crate::models::WishlistItem;
use leptos::prelude::*;

pub(super) fn apply_saved_song(item: RwSignal<WishlistItem>, mut updated: WishlistItem) {
    let existing = item.get_untracked();
    updated.medley_id = existing.medley_id;
    updated.medley_position = existing.medley_position;
    updated.medley_size = existing.medley_size;
    updated.medley_created_by_id = existing.medley_created_by_id;
    updated.medley_created_by = existing.medley_created_by;
    updated.medley_name = existing.medley_name;
    updated.medley_category = existing.medley_category;
    updated.medley_labels = existing.medley_labels;
    updated.feedback = existing.feedback;
    item.set(updated);
}
