use crate::pages::{
    drag_session::PointerDrag,
    list_reorder::item_origin,
    pointer_drag::{drag_disabled, pointer_target_is_interactive},
};
use leptos::prelude::*;

pub(super) const ENTRY_ATTR: &str = "data-plan-entry";

pub(super) type PlanDrag = PointerDrag<uuid::Uuid>;

fn can_start_drag(event: &leptos::ev::PointerEvent) -> bool {
    event.button() == 0 && !drag_disabled() && !pointer_target_is_interactive(event)
}

pub(super) fn start_entry_drag(
    drag: RwSignal<Option<PlanDrag>>,
    entry_id: uuid::Uuid,
    event: &leptos::ev::PointerEvent,
) {
    if !can_start_drag(event) {
        return;
    }
    let (origin_x, origin_y) = item_origin(ENTRY_ATTR, &entry_id.to_string())
        .unwrap_or((event.client_x(), event.client_y()));
    drag.set(Some(PointerDrag::begin(
        entry_id,
        event,
        (event.client_x() - origin_x, event.client_y() - origin_y),
        false,
    )));
}

/// Whether the pointer is over the remove drop zone.
#[cfg(feature = "hydrate")]
pub(super) fn over_remove_target(x: i32, y: i32) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return false;
        };
        let Some(target) = document
            .query_selector("[data-plan-remove]")
            .ok()
            .flatten()
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return false;
        };
        let bounds = target.get_bounding_client_rect();
        if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return false;
        }
        let x = f64::from(x);
        let y = f64::from(y);
        x >= bounds.left() && x <= bounds.right() && y >= bounds.top() && y <= bounds.bottom()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y);
        false
    }
}

/// Section and insert index under the pointer.
#[cfg(feature = "hydrate")]
pub(super) fn drop_target_at(
    x: i32,
    y: i32,
    dragged: uuid::Uuid,
) -> Option<(crate::models::PlanSection, usize)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let element = document.element_from_point(x as f32, y as f32)?;
        let section_el = element
            .closest("[data-plan-section]")
            .ok()
            .flatten()
            .or_else(|| nearest_section(&document, x, y))?;
        let section_name = section_el.get_attribute("data-plan-section")?;
        let section: crate::models::PlanSection = section_name.parse().ok()?;
        let list = section_el.query_selector(".plan-section-entries").ok()??;
        let index = crate::pages::list_reorder::insert_index_in(
            &list,
            ENTRY_ATTR,
            y,
            Some(&dragged.to_string()),
        );
        Some((section, index))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, dragged);
        None
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn nearest_section(document: &web_sys::Document, x: i32, y: i32) -> Option<web_sys::Element> {
    use wasm_bindgen::JsCast;

    let board = document.query_selector(".plan-board").ok().flatten()?;
    let board_html = board.dyn_ref::<web_sys::HtmlElement>()?;
    if !contains_point(&board_html.get_bounding_client_rect(), x, y) {
        return None;
    }
    let mut best: Option<(i32, web_sys::Element)> = None;
    let mut child = board.first_element_child();
    while let Some(section) = child {
        child = section.next_element_sibling();
        if !section.has_attribute("data-plan-section") {
            continue;
        }
        let Some(html) = section.dyn_ref::<web_sys::HtmlElement>() else {
            continue;
        };
        let distance = distance_to_rect(&html.get_bounding_client_rect(), x, y);
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((distance, section));
        }
    }
    best.map(|(_, section)| section)
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn contains_point(bounds: &web_sys::DomRect, x: i32, y: i32) -> bool {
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

#[cfg(feature = "hydrate")]
pub(super) fn preview_dragged_item(drag: PlanDrag) {
    if !drag.dragging {
        return;
    }
    crate::pages::list_reorder::update_dragged_preview(
        ENTRY_ATTR,
        &drag.payload.to_string(),
        drag.x,
        drag.y,
        drag.grab_x,
        drag.grab_y,
        true,
    );
}
