#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use super::list_reorder::{find_item, item_origin, items_in, reorder_generation};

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
