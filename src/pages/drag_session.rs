//! Shared pointer-drag session for the wishlist and program boards.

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
        if !current.dragging
            && threshold
            && !crate::pages::pointer_drag::passed_threshold(delta_x, delta_y)
        {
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
