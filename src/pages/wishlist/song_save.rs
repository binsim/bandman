use super::modify_song::{wishlist_update, wishlist_update_song_information};
use crate::models::{SongMetadataSelection, WishlistItem};
use leptos::prelude::*;

pub(super) async fn save_song_information(
    item: &WishlistItem,
    link: String,
    tempo: String,
    musical_key: String,
) -> Result<WishlistItem, ServerFnError> {
    wishlist_update_song_information(item.id, link, tempo, musical_key).await
}

pub(super) async fn save_song_details(
    item: &WishlistItem,
    title: String,
    artist: String,
    link: String,
    tempo: String,
    musical_key: String,
) -> Result<WishlistItem, ServerFnError> {
    wishlist_update(
        item.id,
        title,
        artist,
        link,
        tempo,
        musical_key,
        Some(SongMetadataSelection {
            category_id: item.song_category.as_ref().map(|category| category.id),
            label_ids: item.labels.iter().map(|label| label.id).collect(),
        }),
    )
    .await
}

pub(super) fn apply_saved_song(item: RwSignal<WishlistItem>, mut updated: WishlistItem) {
    let existing = item.get_untracked();
    updated.medley_category = existing.medley_category;
    updated.medley_labels = existing.medley_labels;
    updated.feedback = existing.feedback;
    item.set(updated);
}
