use crate::pages::list_reorder::{
    animate_reorder, bump_reorder_generation, clear_item_shifts, item_origin, item_tops,
    move_to_index, update_dragged_preview as update_preview,
};

const LIST_SELECTOR: &str = ".wishlist-medley-edit-list";
const ITEM_ATTR: &str = "data-medley-edit-song-id";

pub(super) fn bump_song_drag_generation() -> u32 {
    bump_reorder_generation()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn song_drag_generation() -> u32 {
    crate::pages::list_reorder::reorder_generation()
}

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

pub(super) fn song_row_origin(song_id: uuid::Uuid) -> Option<(i32, i32)> {
    item_origin(ITEM_ATTR, &song_id.to_string())
}

pub(super) fn dragged_song_insert_index(y: i32, dragging: uuid::Uuid) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let list = document.query_selector(LIST_SELECTOR).ok().flatten()?;
        let mut insert_index = 0;
        let mut child = list.first_element_child();
        let pointer_y = f64::from(y);
        use wasm_bindgen::JsCast;
        while let Some(row) = child {
            child = row.next_element_sibling();
            let Some(song_id) = row
                .get_attribute(ITEM_ATTR)
                .and_then(|value| uuid::Uuid::parse_str(&value).ok())
            else {
                continue;
            };
            if song_id == dragging {
                continue;
            }
            let row = row.dyn_into::<web_sys::HtmlElement>().ok()?;
            let Some((_, top)) = item_origin(ITEM_ATTR, &song_id.to_string()) else {
                continue;
            };
            if pointer_y > f64::from(top) + f64::from(row.offset_height()) / 2.0 {
                insert_index += 1;
            }
        }
        Some(insert_index)
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (y, dragging);
        None
    }
}

pub(super) fn move_song_to_index(ids: &mut Vec<uuid::Uuid>, song_id: uuid::Uuid, to_index: usize) {
    move_to_index(ids, song_id, to_index);
}

pub(super) fn song_row_tops() -> Vec<(uuid::Uuid, f64)> {
    item_tops(LIST_SELECTOR, ITEM_ATTR)
        .into_iter()
        .filter_map(|(id, top)| uuid::Uuid::parse_str(&id).ok().map(|id| (id, top)))
        .collect()
}

pub(super) fn clear_song_row_shifts() {
    clear_item_shifts(LIST_SELECTOR, ITEM_ATTR);
}

pub(super) fn update_dragged_preview(song_id: uuid::Uuid, pointer_y: i32, grab_y: i32) {
    update_preview(
        ITEM_ATTR,
        &song_id.to_string(),
        0,
        pointer_y,
        0,
        grab_y,
        false,
    );
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn queue_microtask(callback: impl FnOnce() + 'static) {
    crate::pages::list_reorder::queue_microtask(callback);
}

pub(super) fn animate_song_reorder(previous: Vec<(uuid::Uuid, f64)>, dragging: Option<uuid::Uuid>) {
    let previous = previous
        .into_iter()
        .map(|(id, top)| (id.to_string(), top))
        .collect();
    let dragging = dragging.map(|id| id.to_string());
    animate_reorder(previous, dragging.as_deref(), ITEM_ATTR);
}

#[cfg(test)]
mod tests {
    use super::move_song_to_index;

    #[test]
    fn move_song_to_index_can_return_to_the_middle() {
        let first = uuid::Uuid::from_u128(1);
        let second = uuid::Uuid::from_u128(2);
        let third = uuid::Uuid::from_u128(3);
        let mut ids = vec![first, second, third];

        move_song_to_index(&mut ids, first, 1);
        assert_eq!(ids, vec![second, first, third]);

        move_song_to_index(&mut ids, first, 2);
        assert_eq!(ids, vec![second, third, first]);

        move_song_to_index(&mut ids, first, 1);
        assert_eq!(ids, vec![second, first, third]);
    }
}
