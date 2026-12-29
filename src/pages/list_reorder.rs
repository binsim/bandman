//! Shared live reorder preview and FLIP animation for vertical lists.

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use std::cell::Cell;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
thread_local! {
    static REORDER_GENERATION: Cell<u32> = const { Cell::new(0) };
}

pub(crate) fn bump_reorder_generation() -> u32 {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        REORDER_GENERATION.with(|generation| {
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
pub(crate) fn reorder_generation() -> u32 {
    REORDER_GENERATION.with(Cell::get)
}

pub(crate) fn move_to_index<T: PartialEq>(items: &mut Vec<T>, item: T, to_index: usize) {
    let Some(from_index) = items.iter().position(|existing| *existing == item) else {
        return;
    };
    if from_index == to_index {
        return;
    }
    let item = items.remove(from_index);
    items.insert(to_index.min(items.len()), item);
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

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn find_item(item_attr: &str, item_id: &str) -> Option<web_sys::Element> {
    let document = web_sys::window()?.document()?;
    document
        .query_selector(&format!("[{item_attr}=\"{item_id}\"]"))
        .ok()
        .flatten()
}

/// Insert index among siblings that carry `item_attr`, skipping `skip_id`.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn insert_index_in(
    container: &web_sys::Element,
    item_attr: &str,
    y: i32,
    skip_id: Option<&str>,
) -> usize {
    insert_index_where(container, item_attr, y, |item_id| skip_id != Some(item_id))
}

/// Insert index among siblings that carry `item_attr` and pass `keep`.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn insert_index_where(
    container: &web_sys::Element,
    item_attr: &str,
    y: i32,
    keep: impl Fn(&str) -> bool,
) -> usize {
    use wasm_bindgen::JsCast;

    let mut index = 0;
    let mut child = container.first_element_child();
    while let Some(current) = child {
        child = current.next_element_sibling();
        let Some(item_id) = current.get_attribute(item_attr) else {
            continue;
        };
        if !keep(&item_id) {
            continue;
        }
        let Some((_, top)) = item_origin(item_attr, &item_id) else {
            continue;
        };
        let height = current
            .dyn_ref::<web_sys::HtmlElement>()
            .map(|row| row.offset_height())
            .unwrap_or(0);
        if f64::from(y) > f64::from(top) + f64::from(height) / 2.0 {
            index += 1;
        }
    }
    index
}

pub(crate) fn grab_offset(
    item_attr: &str,
    item_id: &str,
    pointer_x: i32,
    pointer_y: i32,
) -> (i32, i32) {
    let (origin_x, origin_y) = item_origin(item_attr, item_id).unwrap_or((pointer_x, pointer_y));
    (pointer_x - origin_x, pointer_y - origin_y)
}

pub(crate) fn item_origin(item_attr: &str, item_id: &str) -> Option<(i32, i32)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        let item = find_item(item_attr, item_id)?
            .dyn_into::<web_sys::HtmlElement>()
            .ok()?;
        Some(layout_origin(&item))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (item_attr, item_id);
        None
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn collect_items(root: &web_sys::Element, item_attr: &str, items: &mut Vec<web_sys::Element>) {
    if root.has_attribute(item_attr) {
        items.push(root.clone());
    }
    let mut child = root.first_element_child();
    while let Some(current) = child {
        child = current.next_element_sibling();
        collect_items(&current, item_attr, items);
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn items_in(container_selector: &str, item_attr: &str) -> Vec<web_sys::Element> {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return Vec::new();
    };
    let Some(container) = document.query_selector(container_selector).ok().flatten() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    collect_items(&container, item_attr, &mut items);
    items
}

pub(crate) fn item_tops(container_selector: &str, item_attr: &str) -> Vec<(String, f64)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        items_in(container_selector, item_attr)
            .into_iter()
            .filter_map(|item| {
                let id = item.get_attribute(item_attr)?;
                Some((id, item.get_bounding_client_rect().top()))
            })
            .collect()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (container_selector, item_attr);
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
fn set_item_shift(item_attr: &str, item_id: &str, shift: f64, animate: bool) {
    let Some(item) = find_item(item_attr, item_id) else {
        return;
    };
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

pub(crate) fn clear_item_shifts(container_selector: &str, item_attr: &str) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        for item in items_in(container_selector, item_attr) {
            let _ = item.remove_attribute("style");
            if let Some(preview) = item.query_selector("[data-reorder-preview]").ok().flatten() {
                let _ = preview.remove_attribute("style");
            }
        }
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (container_selector, item_attr);
    }
}

pub(crate) fn update_dragged_preview(
    item_attr: &str,
    item_id: &str,
    pointer_x: i32,
    pointer_y: i32,
    grab_x: i32,
    grab_y: i32,
    follow_x: bool,
) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(item) = find_item(item_attr, item_id) else {
            return;
        };
        let Some((origin_x, origin_y)) = item_origin(item_attr, item_id) else {
            return;
        };
        let delta_x = if follow_x {
            pointer_x - grab_x - origin_x
        } else {
            0
        };
        let preview = item
            .query_selector("[data-reorder-preview]")
            .ok()
            .flatten()
            .unwrap_or(item);
        let _ = preview.set_attribute(
            "style",
            &format!(
                "transform: translate3d({delta_x}px, {}px, 0);",
                pointer_y - grab_y - origin_y
            ),
        );
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (
            item_attr, item_id, pointer_x, pointer_y, grab_x, grab_y, follow_x,
        );
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn queue_microtask(callback: impl FnOnce() + 'static) {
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

pub(crate) fn animate_reorder(
    previous: Vec<(String, f64)>,
    dragging: Option<&str>,
    item_attr: &str,
) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        if previous.is_empty() {
            return;
        }
        if prefers_reduced_motion() {
            for (item_id, _) in previous {
                if let Some(item) = find_item(item_attr, &item_id) {
                    let _ = item.remove_attribute("style");
                }
            }
            return;
        }
        let generation = reorder_generation();
        let dragging = dragging.map(str::to_string);
        let item_attr = item_attr.to_string();
        queue_microtask(move || {
            if reorder_generation() != generation {
                return;
            }
            let mut moved = Vec::new();
            for (item_id, old_top) in previous {
                if dragging.as_deref() == Some(item_id.as_str()) {
                    continue;
                }
                let Some((_, new_top)) = item_origin(&item_attr, &item_id) else {
                    continue;
                };
                let delta = old_top - f64::from(new_top);
                if delta.abs() > 0.5 {
                    set_item_shift(&item_attr, &item_id, delta, false);
                    moved.push(item_id);
                }
            }
            request_animation_frame(move || {
                if reorder_generation() != generation {
                    return;
                }
                for item_id in moved {
                    set_item_shift(&item_attr, &item_id, 0.0, true);
                }
            });
        });
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (previous, dragging, item_attr);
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
