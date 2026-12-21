#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use std::cell::Cell;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
thread_local! {
    static SONG_DRAG_GENERATION: Cell<u32> = const { Cell::new(0) };
}

pub(super) fn bump_song_drag_generation() -> u32 {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        SONG_DRAG_GENERATION.with(|generation| {
            let next = generation.get().wrapping_add(1);
            generation.set(next);
            next
        })
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        0
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn song_drag_generation() -> u32 {
    SONG_DRAG_GENERATION.with(Cell::get)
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

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn layout_origin(element: &web_sys::HtmlElement) -> (i32, i32) {
    use wasm_bindgen::JsCast;

    let mut x = 0;
    let mut y = 0;
    let mut current = Some(element.clone());
    while let Some(node) = current {
        x += node.offset_left();
        y += node.offset_top();
        current = node
            .offset_parent()
            .and_then(|parent| parent.dyn_into::<web_sys::HtmlElement>().ok());
    }
    if let Some(window) = web_sys::window() {
        x -= window.scroll_x().unwrap_or(0.0) as i32;
        y -= window.scroll_y().unwrap_or(0.0) as i32;
    }
    (x, y)
}

pub(super) fn song_row_origin(song_id: uuid::Uuid) -> Option<(i32, i32)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        let document = web_sys::window()?.document()?;
        let row = document
            .query_selector(&format!("[data-medley-edit-song-id=\"{song_id}\"]"))
            .ok()
            .flatten()?
            .dyn_into::<web_sys::HtmlElement>()
            .ok()?;
        Some(layout_origin(&row))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = song_id;
        None
    }
}

pub(super) fn dragged_song_insert_index(y: i32, dragging: uuid::Uuid) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let list = document
            .query_selector(".wishlist-medley-edit-list")
            .ok()
            .flatten()?;
        let mut insert_index = 0;
        let mut child = list.first_element_child();
        let pointer_y = f64::from(y);
        use wasm_bindgen::JsCast;
        while let Some(row) = child {
            child = row.next_element_sibling();
            let Some(song_id) = row
                .get_attribute("data-medley-edit-song-id")
                .and_then(|value| uuid::Uuid::parse_str(&value).ok())
            else {
                continue;
            };
            if song_id == dragging {
                continue;
            }
            let row = row.dyn_into::<web_sys::HtmlElement>().ok()?;
            let (_, top) = layout_origin(&row);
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
    let Some(from_index) = ids.iter().position(|id| *id == song_id) else {
        return;
    };
    if from_index == to_index {
        return;
    }
    let song_id = ids.remove(from_index);
    ids.insert(to_index.min(ids.len()), song_id);
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn song_row_layout_top(song_id: uuid::Uuid) -> Option<f64> {
    song_row_origin(song_id).map(|(_, top)| f64::from(top))
}

pub(super) fn song_row_tops() -> Vec<(uuid::Uuid, f64)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return Vec::new();
        };
        let Some(list) = document
            .query_selector(".wishlist-medley-edit-list")
            .ok()
            .flatten()
        else {
            return Vec::new();
        };
        let mut tops = Vec::new();
        let mut child = list.first_element_child();
        while let Some(row) = child {
            child = row.next_element_sibling();
            let Some(song_id) = row
                .get_attribute("data-medley-edit-song-id")
                .and_then(|value| uuid::Uuid::parse_str(&value).ok())
            else {
                continue;
            };
            tops.push((song_id, row.get_bounding_client_rect().top()));
        }
        tops
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        Vec::new()
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|media| media.matches())
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn set_song_row_shift(song_id: uuid::Uuid, shift: f64, animate: bool) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(row) = document
        .query_selector(&format!("[data-medley-edit-song-id=\"{song_id}\"]"))
        .ok()
        .flatten()
    else {
        return;
    };
    if row.class_list().contains("is-pointer-dragging") {
        return;
    }
    if animate {
        let _ = row.set_attribute(
            "style",
            &format!(
                "transition: transform 200ms cubic-bezier(0.2, 0.8, 0.2, 1); transform: translate3d(0, {shift}px, 0);"
            ),
        );
    } else {
        let _ = row.set_attribute(
            "style",
            &format!("transition: none; transform: translate3d(0, {shift}px, 0);"),
        );
    }
}

pub(super) fn clear_song_row_shifts() {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(list) = document
            .query_selector(".wishlist-medley-edit-list")
            .ok()
            .flatten()
        else {
            return;
        };
        let mut child = list.first_element_child();
        while let Some(row) = child {
            child = row.next_element_sibling();
            let _ = row.remove_attribute("style");
        }
    }
}

pub(super) fn update_dragged_preview(song_id: uuid::Uuid, pointer_y: i32, grab_y: i32) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(row) = document
            .query_selector(&format!("[data-medley-edit-song-id=\"{song_id}\"]"))
            .ok()
            .flatten()
        else {
            return;
        };
        let Some((_, origin_y)) = song_row_origin(song_id) else {
            return;
        };
        let _ = row.set_attribute(
            "style",
            &format!(
                "transform: translate3d(0, {}px, 0);",
                pointer_y - grab_y - origin_y
            ),
        );
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (song_id, pointer_y, grab_y);
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn queue_microtask(callback: impl FnOnce() + 'static) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = wasm_bindgen::closure::Closure::once_into_js(callback);
    window.queue_microtask(callback.unchecked_ref());
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn request_animation_frame(callback: impl FnOnce() + 'static) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = wasm_bindgen::closure::Closure::once_into_js(callback);
    let _ = window.request_animation_frame(callback.unchecked_ref());
}

pub(super) fn animate_song_reorder(previous: Vec<(uuid::Uuid, f64)>, dragging: Option<uuid::Uuid>) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        if previous.is_empty() || prefers_reduced_motion() {
            return;
        }
        let generation = song_drag_generation();
        queue_microtask(move || {
            if song_drag_generation() != generation {
                return;
            }
            let mut moved = Vec::new();
            for (song_id, old_top) in previous {
                if dragging == Some(song_id) {
                    continue;
                }
                let Some(new_top) = song_row_layout_top(song_id) else {
                    continue;
                };
                let delta = old_top - new_top;
                if delta.abs() > 0.5 {
                    set_song_row_shift(song_id, delta, false);
                    moved.push(song_id);
                }
            }
            request_animation_frame(move || {
                if song_drag_generation() != generation {
                    return;
                }
                for song_id in moved {
                    set_song_row_shift(song_id, 0.0, true);
                }
            });
        });
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (previous, dragging);
    }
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
