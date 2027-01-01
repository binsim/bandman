//! Reusable drag-and-drop board, item, and drop target.

mod dom;
mod reorder;
mod session;

pub use reorder::{animate_reorder, item_tops, move_to_index};
pub use session::{click_follows_drag, click_target_is_interactive};

use dom::{
    clear_drag_dom, drop_at, follow_pointer, grab_from_point, scroll_area_toward,
    set_body_dragging, sync_drag_dom,
};
use leptos::prelude::*;
use reorder::clear_item_shifts;
use session::{PointerDrag, can_start_drag, listen_pointer_drag};

/// Encoded identity of a drop target.
pub trait DropTarget: Clone + PartialEq + Send + Sync + 'static {
    fn drop_key(&self) -> String;
}

/// Payload that can be dragged onto typed drop targets.
pub trait DragItem: Clone + Copy + PartialEq + Send + Sync + 'static {
    type Target: DropTarget;

    fn key(&self) -> String;
    fn decode_target(value: &str) -> Option<Self::Target>;
    fn accepts(&self, _target: &Self::Target) -> bool {
        true
    }
}

/// Where a dragged item would land.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop<P: DragItem> {
    pub item: P,
    pub target: P::Target,
    pub index: usize,
}

#[derive(Clone, Copy)]
struct DragBoard<P: DragItem> {
    drag: RwSignal<Option<PointerDrag<P>>>,
    active: RwSignal<bool>,
}

#[derive(Clone, Copy)]
struct DropHover {
    key: RwSignal<Option<String>>,
}

/// The currently dragged payload, if a drag is in progress.
pub fn use_active_drag<P: DragItem>() -> Option<P> {
    let board = use_context::<DragBoard<P>>()?;
    if !board.active.get() {
        return None;
    }
    board.drag.get_untracked().map(|drag| drag.payload)
}

/// Pointer listeners, preview, and drop handling for one board.
#[component]
pub fn DragDropArea<P>(
    on_drop: Callback<Drop<P>>,
    #[prop(optional)] on_preview: Option<Callback<Drop<P>>>,
    #[prop(optional, into)] snapshot: Option<Callback<()>>,
    #[prop(optional, into)] restore: Option<Callback<()>>,
    children: Children,
) -> impl IntoView
where
    P: DragItem,
{
    let drag = RwSignal::new(None::<PointerDrag<P>>);
    let active = RwSignal::new(false);
    let hover = StoredValue::new(None::<Drop<P>>);
    let hover_key = RwSignal::new(None::<String>);
    provide_context(DragBoard { drag, active });
    provide_context(DropHover { key: hover_key });
    let edge_scrolling = StoredValue::new(false);
    let hover_pending = StoredValue::new(false);
    let pending_flip = StoredValue::new(None::<(Vec<(String, f64)>, String)>);

    let finish = move |current: PointerDrag<P>, point: Option<(i32, i32)>| {
        let drop = point.and_then(|(x, y)| {
            drop_at(&current.payload, x, y).map(|(target, index)| Drop {
                item: current.payload,
                target,
                index,
            })
        });
        end_drag(hover, hover_key);
        active.set(false);
        if current.dragging
            && let Some(drop) = drop
        {
            on_drop.run(drop);
        } else if current.dragging
            && let Some(restore) = restore
        {
            restore.run(());
        }
        if current.dragging {
            session::suppress_click_after_drag();
        }
        edge_scrolling.set_value(false);
        hover_pending.set_value(false);
        pending_flip.set_value(None);
    };

    let update_hover = move |current: PointerDrag<P>| {
        let found = drop_at(&current.payload, current.x, current.y);
        let next_hover = found.clone().map(|(target, index)| Drop {
            item: current.payload,
            target,
            index,
        });
        if hover.get_value() != next_hover {
            if let (Some(on_preview), Some(drop)) = (on_preview, next_hover.clone()) {
                let previous = item_tops();
                on_preview.run(drop);
                // Measure after the remounted card is lifted again. Doing it
                // earlier counts both the card and the placeholder.
                pending_flip.set_value(Some((previous, current.payload.key())));
            } else if next_hover.is_none()
                && let Some(restore) = restore
            {
                pending_flip.set_value(None);
                restore.run(());
            }
            hover_key.set(next_hover.as_ref().map(|drop| drop.target.drop_key()));
            hover.set_value(next_hover);
        }
        sync_found(&current, found.as_ref());
        if on_preview.is_some() || restore.is_some() {
            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            {
                dom::queue_microtask(move || {
                    if let Some(drag_state) = drag.get_untracked()
                        && drag_state.dragging
                    {
                        let found = drop_at(&drag_state.payload, drag_state.x, drag_state.y);
                        sync_found(&drag_state, found.as_ref());
                        if let Some((previous, key)) = pending_flip.get_value() {
                            pending_flip.set_value(None);
                            animate_reorder(previous, Some(&key));
                        }
                    } else {
                        pending_flip.set_value(None);
                    }
                });
            }
            #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
            if let Some((previous, key)) = pending_flip.get_value() {
                pending_flip.set_value(None);
                animate_reorder(previous, Some(&key));
            }
        }
    };

    listen_pointer_drag(
        drag,
        move |current| {
            if !active.get_untracked() {
                active.set(true);
                set_body_dragging(true);
                if let Some(snapshot) = snapshot {
                    snapshot.run(());
                }
            }
            follow_pointer(&current);
            let scrolled = scroll_area_toward(current.x, current.y);
            if scrolled && !edge_scrolling.get_value() {
                edge_scrolling.set_value(true);
                follow_edge_scroll(drag, edge_scrolling, update_hover);
            }
            if !edge_scrolling.get_value() {
                schedule_hover(drag, hover_pending, update_hover);
            }
        },
        move |current, x, y| finish(current, Some((x, y))),
        move |current| finish(current, None),
    );

    children().into_any().add_any_attr((
        leptos::tachys::html::attribute::custom::custom_attribute("data-drag-area", ""),
        leptos::tachys::html::class::class(("is-pointer-dragging", move || active.get())),
    ))
}

fn schedule_hover<P: DragItem>(
    drag: RwSignal<Option<PointerDrag<P>>>,
    hover_pending: StoredValue<bool>,
    update_hover: impl Fn(PointerDrag<P>) + Copy + 'static,
) {
    if hover_pending.get_value() {
        return;
    }
    hover_pending.set_value(true);
    let run = move || {
        hover_pending.set_value(false);
        if let Some(current) = drag.get_untracked()
            && current.dragging
        {
            update_hover(current);
        }
    };
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    dom::request_animation_frame(run);
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    run();
}

fn follow_edge_scroll<P: DragItem>(
    drag: RwSignal<Option<PointerDrag<P>>>,
    edge_scrolling: StoredValue<bool>,
    update_hover: impl Fn(PointerDrag<P>) + Copy + 'static,
) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        dom::request_animation_frame(move || {
            let Some(current) = drag.get_untracked() else {
                edge_scrolling.set_value(false);
                return;
            };
            if !current.dragging || !scroll_area_toward(current.x, current.y) {
                edge_scrolling.set_value(false);
                if current.dragging {
                    update_hover(current);
                }
                return;
            }
            update_hover(current);
            follow_edge_scroll(drag, edge_scrolling, update_hover);
        });
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (drag, edge_scrolling, update_hover);
    }
}

fn sync_found<P: DragItem>(current: &PointerDrag<P>, found: Option<&(P::Target, usize)>) {
    let drop_key = found.map(|(target, _)| target.drop_key());
    let index = found.map(|(_, index)| *index).unwrap_or(0);
    sync_drag_dom(current, drop_key.as_deref(), index);
}

fn end_drag<P: DragItem>(hover: StoredValue<Option<Drop<P>>>, hover_key: RwSignal<Option<String>>) {
    clear_drag_dom();
    clear_item_shifts();
    hover.set_value(None);
    hover_key.set(None);
}

#[component]
pub fn Draggable<P>(item: P, #[prop(optional)] handle: bool, children: Children) -> impl IntoView
where
    P: DragItem,
{
    let board = expect_context::<DragBoard<P>>();
    let key = item.key();
    let dragging = {
        let key = key.clone();
        move || {
            board.active.get()
                && board
                    .drag
                    .get_untracked()
                    .is_some_and(|drag| drag.payload.key() == key)
        }
    };

    children().into_any().add_any_attr((
        leptos::tachys::html::attribute::custom::custom_attribute("data-drag-id", key.clone()),
        leptos::tachys::html::class::class(("is-pointer-draggable", true)),
        leptos::tachys::html::class::class(("is-pointer-dragging", dragging)),
        leptos::tachys::html::event::on(
            leptos::ev::pointerdown,
            move |event: leptos::ev::PointerEvent| {
                if !can_start_drag(&event, handle) {
                    return;
                }
                event.stop_propagation();
                session::clear_suppressed_click();
                let (grab, size) = grab_from_point(&key, event.client_x(), event.client_y());
                board
                    .drag
                    .set(Some(PointerDrag::begin(item, &event, grab, size)));
            },
        ),
        leptos::tachys::html::event::on(
            leptos::ev::mousedown,
            move |event: leptos::ev::MouseEvent| {
                if board.drag.get_untracked().is_some() {
                    event.prevent_default();
                }
            },
        ),
        leptos::tachys::html::event::on(leptos::ev::dragstart, |event: leptos::ev::DragEvent| {
            event.prevent_default();
        }),
    ))
}

/// Accepts a dragged item on this target.
#[component]
pub fn Droppable<T>(target: T, #[prop(optional)] exact: bool, children: Children) -> impl IntoView
where
    T: DropTarget,
{
    let hover = expect_context::<DropHover>();
    let drop_key = target.drop_key();
    let active_key = drop_key.clone();
    let active = move || hover.key.get().as_deref() == Some(active_key.as_str());

    children().into_any().add_any_attr((
        leptos::tachys::html::attribute::custom::custom_attribute("data-drop-id", drop_key),
        leptos::tachys::html::attribute::custom::custom_attribute(
            "data-drop-exact",
            exact.then_some(""),
        ),
        leptos::tachys::html::class::class(("is-pointer-drop-target", active)),
    ))
}
