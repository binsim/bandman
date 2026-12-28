//! Shared pointer-drag helpers for the wishlist, program, and plan boards.

use crate::pages::{drag_session::PointerDrag, list_reorder::grab_offset};
use leptos::prelude::*;

pub(crate) fn start_item_drag<T: Clone + Copy + PartialEq + Send + Sync + 'static>(
    drag: RwSignal<Option<PointerDrag<T>>>,
    payload: T,
    item_attr: &str,
    item_id: &str,
    event: &leptos::ev::PointerEvent,
) {
    if !can_start_drag(event) {
        return;
    }
    drag.set(Some(PointerDrag::begin(
        payload,
        event,
        grab_offset(item_attr, item_id, event.client_x(), event.client_y()),
        false,
    )));
}

pub(crate) fn passed_threshold(delta_x: i32, delta_y: i32) -> bool {
    delta_x * delta_x + delta_y * delta_y > 64
}

pub(crate) fn follow_transform(delta_x: i32, delta_y: i32) -> String {
    format!("translate3d({delta_x}px, {delta_y}px, 0) scale(1.02)")
}

pub(crate) fn can_start_drag(event: &leptos::ev::PointerEvent) -> bool {
    event.button() == 0 && !drag_disabled() && !pointer_target_is_interactive(event)
}

pub(crate) fn drag_disabled() -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        web_sys::window()
            .and_then(|window| {
                window
                    .match_media("(max-width: 899px), (pointer: coarse)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|media| media.matches())
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        false
    }
}

#[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
pub(crate) fn pointer_target_is_interactive(_: &leptos::ev::PointerEvent) -> bool {
    false
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn pointer_target_is_interactive(event: &leptos::ev::PointerEvent) -> bool {
    use wasm_bindgen::JsCast;

    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| {
            target
                .closest(
                    "button:not(.wishlist-medley-toggle), input, select, textarea, [role='button']",
                )
                .ok()
                .flatten()
        })
        .is_some()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(crate) fn click_target_is_interactive(event: &leptos::ev::MouseEvent) -> bool {
    use wasm_bindgen::JsCast;

    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| {
            target
                .closest("a, button, input, select, textarea, [role='button'], .plan-entry-note")
                .ok()
                .flatten()
        })
        .is_some()
}

#[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
pub(crate) fn click_target_is_interactive(_: &leptos::ev::MouseEvent) -> bool {
    false
}
