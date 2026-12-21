use super::modify_song::{wishlist_update_song_information, wishlist_update_song_title};
use crate::models::WishlistItem;
use leptos::prelude::*;

pub(super) async fn save_song_information(
    item: &WishlistItem,
    link: String,
    tempo: String,
    musical_key: String,
) -> Result<WishlistItem, ServerFnError> {
    wishlist_update_song_information(item.id, link, tempo, musical_key).await
}

pub(super) async fn save_song_title(
    item: &WishlistItem,
    title: String,
    artist: String,
) -> Result<WishlistItem, ServerFnError> {
    wishlist_update_song_title(item.id, title, artist).await
}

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
