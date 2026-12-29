//! Shared pointer-drag session for the wishlist, program, and plan boards.

use crate::pages::list_reorder::grab_offset;
use leptos::prelude::*;

/// One pointer drag: payload plus the pointer geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PointerDrag<T> {
    pub payload: T,
    pub pointer_id: i32,
    pub start_x: i32,
    pub start_y: i32,
    pub grab_x: i32,
    pub grab_y: i32,
    pub x: i32,
    pub y: i32,
    pub dragging: bool,
}

impl<T> PointerDrag<T> {
    pub(crate) fn begin(
        payload: T,
        event: &leptos::ev::PointerEvent,
        grab: (i32, i32),
        dragging: bool,
    ) -> Self {
        Self {
            payload,
            pointer_id: event.pointer_id(),
            start_x: event.client_x(),
            start_y: event.client_y(),
            grab_x: grab.0,
            grab_y: grab.1,
            x: event.client_x(),
            y: event.client_y(),
            dragging,
        }
    }
}

/// Installs window listeners for an in-progress pointer drag.
///
/// `threshold`: wait until the pointer moves far enough before `dragging` becomes true.
/// The medley editor starts from a handle and skips that wait.
pub(crate) fn listen_pointer_drag<T>(
    drag: RwSignal<Option<PointerDrag<T>>>,
    threshold: bool,
    on_move: impl Fn(PointerDrag<T>) + Clone + 'static,
    on_up: impl Fn(PointerDrag<T>, i32, i32) + Clone + 'static,
    on_cancel: impl Fn(PointerDrag<T>) + Clone + 'static,
) where
    T: Copy + Send + Sync + 'static,
{
    let move_listener = window_event_listener(leptos::ev::pointermove, move |event| {
        let Some(mut current) = drag.get_untracked() else {
            return;
        };
        if event.pointer_id() != current.pointer_id {
            return;
        }
        let delta_x = event.client_x() - current.start_x;
        let delta_y = event.client_y() - current.start_y;
        if !current.dragging && threshold && !passed_threshold(delta_x, delta_y) {
            return;
        }
        event.prevent_default();
        current.dragging = true;
        current.x = event.client_x();
        current.y = event.client_y();
        drag.set(Some(current));
        on_move(current);
    });
    let up_listener = window_event_listener(leptos::ev::pointerup, move |event| {
        let Some(current) = drag.get_untracked() else {
            return;
        };
        if event.pointer_id() != current.pointer_id {
            return;
        }
        drag.set(None);
        on_up(current, event.client_x(), event.client_y());
    });
    let cancel_listener = window_event_listener(leptos::ev::pointercancel, move |event| {
        let Some(current) = drag.get_untracked() else {
            return;
        };
        if event.pointer_id() != current.pointer_id {
            return;
        }
        drag.set(None);
        on_cancel(current);
    });
    on_cleanup(move || {
        move_listener.remove();
        up_listener.remove();
        cancel_listener.remove();
    });
}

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
