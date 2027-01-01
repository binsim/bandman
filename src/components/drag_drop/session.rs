//! Pointer session shared by every drag-and-drop board.

use leptos::prelude::*;
use std::cell::Cell;

thread_local! {
    static SUPPRESS_CLICK: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn suppress_click_after_drag() {
    SUPPRESS_CLICK.with(|flag| flag.set(true));
}

pub(crate) fn clear_suppressed_click() {
    SUPPRESS_CLICK.with(|flag| flag.set(false));
}

fn click_suppressed() -> bool {
    SUPPRESS_CLICK.with(Cell::get)
}

pub fn click_follows_drag() -> bool {
    click_suppressed()
}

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
    pub width: f64,
    pub height: f64,
    pub dragging: bool,
}

impl<T> PointerDrag<T> {
    pub(crate) fn begin(
        payload: T,
        event: &leptos::ev::PointerEvent,
        grab: (i32, i32),
        size: (f64, f64),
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
            width: size.0,
            height: size.1,
            dragging: false,
        }
    }
}

/// Installs window listeners for an in-progress pointer drag.
pub(crate) fn listen_pointer_drag<T>(
    drag: RwSignal<Option<PointerDrag<T>>>,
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
        if !current.dragging && !passed_threshold(delta_x, delta_y) {
            return;
        }
        event.prevent_default();
        current.dragging = true;
        current.x = event.client_x();
        current.y = event.client_y();
        drag.set(Some(current));
        on_move(current);
    });
    let finish_pointer = move |pointer_id: i32| {
        let current = drag.get_untracked()?;
        if pointer_id != current.pointer_id {
            return None;
        }
        drag.set(None);
        Some(current)
    };
    let up_listener = window_event_listener(leptos::ev::pointerup, move |event| {
        if let Some(current) = finish_pointer(event.pointer_id()) {
            on_up(current, event.client_x(), event.client_y());
        }
    });
    let cancel_listener = window_event_listener(leptos::ev::pointercancel, move |event| {
        if let Some(current) = finish_pointer(event.pointer_id()) {
            on_cancel(current);
        }
    });
    let click_listener = window_event_listener(leptos::ev::click, move |event| {
        if click_suppressed() {
            event.prevent_default();
            event.stop_propagation();
        }
    });
    let clear_click = window_event_listener(leptos::ev::pointerdown, move |_| {
        clear_suppressed_click();
    });
    on_cleanup(move || {
        move_listener.remove();
        up_listener.remove();
        cancel_listener.remove();
        click_listener.remove();
        clear_click.remove();
    });
}

fn passed_threshold(delta_x: i32, delta_y: i32) -> bool {
    delta_x * delta_x + delta_y * delta_y > 64
}

pub(crate) fn can_start_drag(event: &leptos::ev::PointerEvent, handle: bool) -> bool {
    if event.button() != 0 || drag_disabled() {
        return false;
    }
    if pointer_target_is_interactive(event) {
        return false;
    }
    if handle {
        pointer_target_in_handle(event)
    } else {
        true
    }
}

fn drag_disabled() -> bool {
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
fn pointer_target_is_interactive(_: &leptos::ev::PointerEvent) -> bool {
    false
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn pointer_target_is_interactive(event: &leptos::ev::PointerEvent) -> bool {
    target_closest(
        event.target(),
        "button:not(.wishlist-medley-toggle):not([data-drag-handle]), input, select, textarea, [role='button']",
    )
}

#[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
fn pointer_target_in_handle(_: &leptos::ev::PointerEvent) -> bool {
    false
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn pointer_target_in_handle(event: &leptos::ev::PointerEvent) -> bool {
    target_closest(event.target(), "[data-drag-handle]")
}

#[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
pub fn click_target_is_interactive(_: &leptos::ev::MouseEvent) -> bool {
    click_suppressed()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub fn click_target_is_interactive(event: &leptos::ev::MouseEvent) -> bool {
    click_suppressed()
        || target_closest(
            event.target(),
            "a, button, input, select, textarea, [role='button'], .plan-entry-note",
        )
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn target_closest(target: Option<web_sys::EventTarget>, selector: &str) -> bool {
    use wasm_bindgen::JsCast;

    target
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| target.closest(selector).ok().flatten())
        .is_some()
}
