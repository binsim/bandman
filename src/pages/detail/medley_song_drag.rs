pub(super) const LIST_SELECTOR: &str = ".wishlist-medley-edit-list";
pub(super) const ITEM_ATTR: &str = "data-medley-edit-song-id";

pub(super) fn move_song(ids: &mut [uuid::Uuid], song_id: uuid::Uuid, delta: isize) {
    let Some(index) = ids.iter().position(|id| *id == song_id) else {
        return;
    };
    let target = index as isize + delta;
    if target < 0 || target >= ids.len() as isize {
        return;
    }
    ids.swap(index, target as usize);
}

pub(super) fn dragged_song_insert_index(y: i32, dragging: uuid::Uuid) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let list = document.query_selector(LIST_SELECTOR).ok().flatten()?;
        Some(crate::pages::list_reorder::insert_index_in(
            &list,
            ITEM_ATTR,
            y,
            Some(&dragging.to_string()),
        ))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (y, dragging);
        None
    }
}
