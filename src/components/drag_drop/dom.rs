//! DOM hit testing, placeholder placement, and lifting the dragged card.

use super::DragItem;
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use super::DropTarget;
use super::session::PointerDrag;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) const DRAG_ID_ATTR: &str = "data-drag-id";
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const DROP_ID_ATTR: &str = "data-drop-id";
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const DROP_LIST_ATTR: &str = "data-drop-list";
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const DROP_EXACT_ATTR: &str = "data-drop-exact";
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const PLACEHOLDER_ATTR: &str = "data-drag-placeholder";
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const DROP_SHRINK_ATTR: &str = "data-drop-shrink";
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const REMOVING_CLASS: &str = "is-pointer-removing";

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn query(selector: &str) -> Option<web_sys::Element> {
    document()?.query_selector(selector).ok().flatten()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn drag_area() -> Option<web_sys::Element> {
    query("[data-drag-id][popover]")
        .and_then(|item| item.closest("[data-drag-area]").ok().flatten())
        .or_else(|| query("[data-drag-area]"))
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn find_item(key: &str) -> Option<web_sys::Element> {
    query(&format!("[{DRAG_ID_ATTR}=\"{key}\"]"))
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn for_each_element(root: &web_sys::Element, visit: &mut impl FnMut(&web_sys::Element)) {
    visit(root);
    let mut child = root.first_element_child();
    while let Some(current) = child {
        child = current.next_element_sibling();
        for_each_element(&current, visit);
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
pub(super) fn request_animation_frame(callback: impl FnOnce() + 'static) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = wasm_bindgen::closure::Closure::once_into_js(callback);
    let _ = window.request_animation_frame(callback.unchecked_ref());
}

pub(super) fn drop_at<P: DragItem>(item: &P, x: i32, y: i32) -> Option<(P::Target, usize)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let area = drag_area()?;
        let point = document()?.element_from_point(x as f32, y as f32);
        if let Some(hit) = point
            .as_ref()
            .and_then(|element| accepting_drop(element, item))
        {
            let exact = hit.2;
            if exact || point_in_area(&area, x, y) {
                return Some(finish_drop(hit, item, y));
            }
        }
        if point.as_ref().is_some_and(over_drop_target) {
            return None;
        }
        if !point_in_area(&area, x, y) {
            return None;
        }
        nearest_drop(&area, item, x, y).map(|hit| finish_drop(hit, item, y))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (item, x, y);
        None
    }
}

pub(super) fn follow_pointer<P: DragItem>(drag: &PointerDrag<P>) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        lift_item(&drag.payload.key(), drag);
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = drag;
    }
}

pub(super) fn sync_drag_dom<P: DragItem>(
    drag: &PointerDrag<P>,
    drop_key: Option<&str>,
    index: usize,
) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let key = drag.payload.key();
        lift_item(&key, drag);
        mark_removing(&key, drop_key);
        place_placeholder(&key, drop_key, index, drag.height);
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (drag, drop_key, index);
    }
}

pub(super) fn clear_drag_dom() {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        if let Some(placeholder) = query(&format!("[{PLACEHOLDER_ATTR}]")) {
            placeholder.remove();
        }
        if let Some(item) = query("[data-drag-id][popover]") {
            if let Some(html) = item.dyn_ref::<web_sys::HtmlElement>() {
                let _ = html.hide_popover();
            }
            let _ = item.remove_attribute("style");
            let _ = item.remove_attribute("popover");
            let _ = item.class_list().remove_1(REMOVING_CLASS);
        }
        set_body_dragging(false);
    }
}

pub(super) fn set_body_dragging(active: bool) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(body) = document().and_then(|document| document.body()) else {
            return;
        };
        if active {
            let _ = body.class_list().add_1("is-pointer-dragging");
        } else {
            let _ = body.class_list().remove_1("is-pointer-dragging");
        }
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = active;
    }
}

pub(super) fn grab_from_point(key: &str, x: i32, y: i32) -> ((i32, i32), (f64, f64)) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(item) = find_item(key) else {
            return ((0, 0), (0.0, 0.0));
        };
        let bounds = item.get_bounding_client_rect();
        (
            (x - bounds.left() as i32, y - bounds.top() as i32),
            (bounds.width(), bounds.height()),
        )
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (key, x, y);
        ((0, 0), (0.0, 0.0))
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn finish_drop<P: DragItem>(
    (element, target, exact): (web_sys::Element, P::Target, bool),
    item: &P,
    y: i32,
) -> (P::Target, usize) {
    let index = if exact {
        0
    } else {
        insert_index(&element, &target.drop_key(), &item.key(), y)
    };
    (target, index)
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn accepting_drop<P: DragItem>(
    element: &web_sys::Element,
    item: &P,
) -> Option<(web_sys::Element, P::Target, bool)> {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if let Some(target) = decode_target::<P>(&node)
            && item.accepts(&target)
        {
            return Some((node.clone(), target, node.has_attribute(DROP_EXACT_ATTR)));
        }
        current = node.parent_element();
    }
    None
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn nearest_drop<P: DragItem>(
    area: &web_sys::Element,
    item: &P,
    x: i32,
    y: i32,
) -> Option<(web_sys::Element, P::Target, bool)> {
    use wasm_bindgen::JsCast;

    let mut best: Option<(i32, web_sys::Element, P::Target)> = None;
    for element in drop_elements(area) {
        let Some(target) = decode_target::<P>(&element) else {
            continue;
        };
        if !item.accepts(&target) {
            continue;
        }
        let Some(html) = element.dyn_ref::<web_sys::HtmlElement>() else {
            continue;
        };
        let distance = distance_to_rect(&html.get_bounding_client_rect(), x, y);
        if best
            .as_ref()
            .is_none_or(|(best_distance, _, _)| distance < *best_distance)
        {
            best = Some((distance, element, target));
        }
    }
    best.map(|(_, element, target)| {
        let exact = element.has_attribute(DROP_EXACT_ATTR);
        (element, target, exact)
    })
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn decode_target<P: DragItem>(element: &web_sys::Element) -> Option<P::Target> {
    P::decode_target(&element.get_attribute(DROP_ID_ATTR)?)
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn over_drop_target(element: &web_sys::Element) -> bool {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if node.has_attribute(DROP_ID_ATTR) {
            return true;
        }
        current = node.parent_element();
    }
    false
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn insert_index(container: &web_sys::Element, drop_key: &str, skip_id: &str, y: i32) -> usize {
    let mut index = 0;
    for item in owned_items(container, drop_key) {
        if item.get_attribute(DRAG_ID_ATTR).as_deref() == Some(skip_id) {
            continue;
        }
        let bounds = item.get_bounding_client_rect();
        // client_y is truncated, so a center drop can sit just above the midpoint.
        if f64::from(y) >= (bounds.top() + bounds.height() / 2.0).floor() {
            index += 1;
        }
    }
    index
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn owned_items(root: &web_sys::Element, drop_key: &str) -> Vec<web_sys::Element> {
    let mut items = Vec::new();
    for_each_element(root, &mut |item| {
        if item.has_attribute(DRAG_ID_ATTR) && owner_drop_key(item).as_deref() == Some(drop_key) {
            items.push(item.clone());
        }
    });
    items
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn owner_drop_key(item: &web_sys::Element) -> Option<String> {
    let mut current = item.parent_element();
    while let Some(node) = current {
        if let Some(key) = node.get_attribute(DROP_ID_ATTR) {
            return Some(key);
        }
        current = node.parent_element();
    }
    None
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn drop_elements(root: &web_sys::Element) -> Vec<web_sys::Element> {
    let mut items = Vec::new();
    for_each_element(root, &mut |element| {
        if element.has_attribute(DROP_ID_ATTR) {
            items.push(element.clone());
        }
    });
    items
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn lift_item<P: DragItem>(key: &str, drag: &PointerDrag<P>) {
    use wasm_bindgen::JsCast;

    let Some(item) = find_item(key) else {
        return;
    };
    let left = drag.x - drag.grab_x;
    let top = drag.y - drag.grab_y;
    // The top layer keeps the card visible when a board clips overflow.
    if item.get_attribute("popover").as_deref() != Some("manual") {
        let _ = item.set_attribute("popover", "manual");
    }
    if let Some(html) = item.dyn_ref::<web_sys::HtmlElement>()
        && !html.matches(":popover-open").unwrap_or(false)
    {
        let _ = html.show_popover();
    }
    let style = format!(
        "position:fixed;inset:auto;left:{left}px;top:{top}px;width:{}px;height:{}px;margin:0;overflow:visible;z-index:40;pointer-events:none;transform-origin:{}px {}px;",
        drag.width, drag.height, drag.grab_x, drag.grab_y
    );
    if item.get_attribute("style").as_deref() != Some(style.as_str()) {
        let _ = item.set_attribute("style", &style);
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn mark_removing(key: &str, drop_key: Option<&str>) {
    let Some(item) = find_item(key) else {
        return;
    };
    let shrink = drop_key
        .and_then(|drop_key| query(&format!("[{DROP_ID_ATTR}=\"{drop_key}\"]")))
        .is_some_and(|target| target.has_attribute(DROP_SHRINK_ATTR));
    if shrink {
        let _ = item.class_list().add_1(REMOVING_CLASS);
    } else {
        let _ = item.class_list().remove_1(REMOVING_CLASS);
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn place_placeholder(skip_id: &str, drop_key: Option<&str>, index: usize, height: f64) {
    let Some(document) = document() else {
        return;
    };
    let placeholder = match query(&format!("[{PLACEHOLDER_ATTR}]")) {
        Some(existing) => existing,
        None => {
            let Ok(created) = document.create_element("div") else {
                return;
            };
            let _ = created.set_attribute(PLACEHOLDER_ATTR, "");
            let _ = created.set_attribute("aria-hidden", "true");
            let _ = created.set_attribute("class", "drag-drop-placeholder");
            created
        }
    };
    let _ = placeholder.set_attribute("style", &format!("height:{height}px"));
    let Some(drop_key) = drop_key else {
        insert_before_item(&placeholder, skip_id);
        return;
    };
    let Some(container) = query(&format!("[{DROP_ID_ATTR}=\"{drop_key}\"]")) else {
        return;
    };
    if find_item(skip_id)
        .and_then(|item| owner_drop_key(&item))
        .as_deref()
        == Some(drop_key)
    {
        insert_before_item(&placeholder, skip_id);
        return;
    }
    let items: Vec<_> = owned_items(&container, drop_key)
        .into_iter()
        .filter(|item| item.get_attribute(DRAG_ID_ATTR).as_deref() != Some(skip_id))
        .collect();
    let index = if container.has_attribute(DROP_EXACT_ATTR) {
        items.len()
    } else {
        index
    };
    if let Some(before) = items.get(index) {
        let slot = slot_element(before);
        if let Some(parent) = slot.parent_element() {
            let _ = parent.insert_before(&placeholder, Some(&slot));
        }
    } else if let Some(last) = items.last() {
        let slot = slot_element(last);
        if let Some(parent) = slot.parent_element() {
            let _ = parent.insert_before(&placeholder, slot.next_sibling().as_ref());
        }
    } else if let Some(list) = drop_list(&container) {
        let _ = list.append_child(&placeholder);
    } else {
        placeholder.remove();
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn drop_list(container: &web_sys::Element) -> Option<web_sys::Element> {
    if container.has_attribute(DROP_LIST_ATTR) {
        Some(container.clone())
    } else {
        container
            .query_selector(&format!("[{DROP_LIST_ATTR}]"))
            .ok()
            .flatten()
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn insert_before_item(placeholder: &web_sys::Element, skip_id: &str) {
    if let Some(item) = find_item(skip_id) {
        let slot = slot_element(&item);
        if let Some(parent) = slot.parent_element() {
            let _ = parent.insert_before(placeholder, Some(&slot));
        }
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn slot_element(item: &web_sys::Element) -> web_sys::Element {
    let mut current = item.clone();
    while let Some(parent) = current.parent_element() {
        if parent.has_attribute(DROP_LIST_ATTR) || parent.has_attribute(DROP_ID_ATTR) {
            return current;
        }
        current = parent;
    }
    item.clone()
}

pub(super) fn scroll_area_toward(pointer_x: i32, pointer_y: i32) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        let mut scrolled = false;
        if let Some(area) =
            drag_area().and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
            && area.scroll_width() > area.client_width()
        {
            let bounds = area.get_bounding_client_rect();
            let edge = 48.0;
            let x = f64::from(pointer_x);
            let before = area.scroll_left();
            if x > bounds.right() - edge {
                area.set_scroll_left(before + 16);
            } else if x < bounds.left() + edge {
                area.set_scroll_left((before - 16).max(0));
            }
            scrolled = area.scroll_left() != before;
        }
        if let Some(window) = web_sys::window()
            && let Some(height) = window.inner_height().ok().and_then(|value| value.as_f64())
        {
            let edge = 48.0;
            let y = f64::from(pointer_y);
            let before = window.scroll_y().unwrap_or(0.0);
            if y > height - edge {
                window.scroll_by_with_x_and_y(0.0, 16.0);
            } else if y < edge {
                window.scroll_by_with_x_and_y(0.0, -16.0);
            }
            scrolled = scrolled || window.scroll_y().unwrap_or(0.0) != before;
        }
        scrolled
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (pointer_x, pointer_y);
        false
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn point_in_area(area: &web_sys::Element, x: i32, y: i32) -> bool {
    use wasm_bindgen::JsCast;

    let Some(html) = area.dyn_ref::<web_sys::HtmlElement>() else {
        return false;
    };
    let bounds = html.get_bounding_client_rect();
    let x = f64::from(x);
    let y = f64::from(y);
    x >= bounds.left() && x <= bounds.right() && y >= bounds.top() && y <= bounds.bottom()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn distance_to_rect(bounds: &web_sys::DomRect, x: i32, y: i32) -> i32 {
    axis_distance(x, bounds.left() as i32, bounds.right() as i32)
        + axis_distance(y, bounds.top() as i32, bounds.bottom() as i32)
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn axis_distance(value: i32, start: i32, end: i32) -> i32 {
    if value < start {
        start - value
    } else if value > end {
        value - end
    } else {
        0
    }
}
