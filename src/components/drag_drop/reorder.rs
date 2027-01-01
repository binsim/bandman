//! Live reorder preview and FLIP animation for vertical lists.

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use super::dom::{
    DRAG_ID_ATTR, find_item, for_each_element, query, queue_microtask, request_animation_frame,
};

pub fn move_to_index<T: PartialEq>(items: &mut Vec<T>, item: T, to_index: usize) {
    let Some(from_index) = items.iter().position(|existing| *existing == item) else {
        return;
    };
    if from_index == to_index {
        return;
    }
    let item = items.remove(from_index);
    items.insert(to_index.min(items.len()), item);
}

pub fn item_tops() -> Vec<(String, f64)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        drag_items()
            .into_iter()
            .filter_map(|item| {
                let id = item.get_attribute(DRAG_ID_ATTR)?;
                Some((id, item.get_bounding_client_rect().top()))
            })
            .collect()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        Vec::new()
    }
}

pub(super) fn clear_item_shifts() {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        for item in drag_items() {
            if item.class_list().contains("is-pointer-dragging")
                || item.get_attribute("popover").is_some()
            {
                continue;
            }
            let _ = item.remove_attribute("style");
        }
    }
}

pub fn animate_reorder(previous: Vec<(String, f64)>, dragging: Option<&str>) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        if previous.is_empty() {
            return;
        }
        if prefers_reduced_motion() {
            clear_item_shifts();
            return;
        }
        let dragging = dragging.map(str::to_string);
        queue_microtask(move || {
            clear_item_shifts();
            let mut moved = Vec::new();
            for (item_id, old_top) in &previous {
                if dragging.as_deref() == Some(item_id.as_str()) {
                    continue;
                }
                let Some(item) = find_item(item_id) else {
                    continue;
                };
                let delta = old_top - item.get_bounding_client_rect().top();
                if delta.abs() > 0.5 {
                    moved.push(item_id.clone());
                }
            }
            let moved_ids = moved.clone();
            moved.retain(|item_id| {
                find_item(item_id).is_none_or(|item| !has_moved_ancestor(&item, &moved_ids))
            });
            for item_id in &moved {
                let Some(item) = find_item(item_id) else {
                    continue;
                };
                let Some((_, old_top)) = previous.iter().find(|(id, _)| id == item_id) else {
                    continue;
                };
                let delta = old_top - item.get_bounding_client_rect().top();
                set_item_shift(&item, delta, false);
            }
            request_animation_frame(move || {
                for item_id in moved {
                    if let Some(item) = find_item(&item_id) {
                        set_item_shift(&item, 0.0, true);
                    }
                }
            });
        });
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (previous, dragging);
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn drag_items() -> Vec<web_sys::Element> {
    let Some(area) = query("[data-drag-area]") else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for_each_element(&area, &mut |item| {
        if item.has_attribute(DRAG_ID_ATTR) {
            items.push(item.clone());
        }
    });
    items
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn has_moved_ancestor(item: &web_sys::Element, moved: &[String]) -> bool {
    let mut current = item.parent_element();
    while let Some(node) = current {
        if let Some(id) = node.get_attribute(DRAG_ID_ATTR)
            && moved.iter().any(|moved_id| moved_id == &id)
        {
            return true;
        }
        current = node.parent_element();
    }
    false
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
fn set_item_shift(item: &web_sys::Element, shift: f64, animate: bool) {
    if item.class_list().contains("is-pointer-dragging") {
        return;
    }
    if animate {
        let _ = item.set_attribute(
            "style",
            &format!(
                "transition: transform 200ms cubic-bezier(0.2, 0.8, 0.2, 1); transform: translate3d(0, {shift}px, 0);"
            ),
        );
    } else {
        let _ = item.set_attribute(
            "style",
            &format!("transition: none; transform: translate3d(0, {shift}px, 0);"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::move_to_index;

    #[test]
    fn move_to_index_can_return_to_the_middle() {
        let mut ids = vec![1, 2, 3];

        move_to_index(&mut ids, 1, 1);
        assert_eq!(ids, vec![2, 1, 3]);

        move_to_index(&mut ids, 1, 2);
        assert_eq!(ids, vec![2, 3, 1]);

        move_to_index(&mut ids, 1, 1);
        assert_eq!(ids, vec![2, 1, 3]);
    }
}
