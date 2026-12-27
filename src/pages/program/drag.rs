#[cfg(feature = "hydrate")]
use crate::pages::list_reorder::update_dragged_preview;
use crate::{
    models::ProgramEntryRef,
    pages::{
        drag_session::PointerDrag,
        list_reorder::item_origin,
        pointer_drag::{drag_disabled, pointer_target_is_interactive},
    },
};
use leptos::prelude::*;

pub(super) const ENTRY_ATTR: &str = "data-program-entry";
pub(super) const ROUND_ATTR: &str = "data-program-round";

/// What is being dragged on the program board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ProgramDragKind {
    Entry {
        entry: ProgramEntryRef,
        category_id: Option<uuid::Uuid>,
    },
    Round {
        round_id: uuid::Uuid,
        category_id: Option<uuid::Uuid>,
    },
}

pub(super) type ProgramDrag = PointerDrag<ProgramDragKind>;

impl ProgramDragKind {
    #[cfg(feature = "hydrate")]
    pub(super) fn category_id(self) -> Option<uuid::Uuid> {
        match self {
            Self::Entry { category_id, .. } | Self::Round { category_id, .. } => category_id,
        }
    }
}

/// Drop target under the pointer: the round (`None` = "no round") and the insert index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DropTarget {
    pub(super) round_id: Option<uuid::Uuid>,
    pub(super) index: usize,
    pub(super) new_round: bool,
}

pub(super) fn entry_key(entry: ProgramEntryRef) -> String {
    match entry {
        ProgramEntryRef::Song(id) => format!("song-{id}"),
        ProgramEntryRef::Medley(id) => format!("medley-{id}"),
    }
}

pub(super) fn category_key(category_id: Option<uuid::Uuid>) -> String {
    category_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string())
}

pub(super) fn round_key(round_id: Option<uuid::Uuid>) -> String {
    round_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "none".to_string())
}

pub(super) fn category_selector(category_id: Option<uuid::Uuid>) -> String {
    format!(
        "[data-testid=\"program-category\"][data-program-category=\"{}\"]",
        category_key(category_id)
    )
}

fn grab_offset(item_attr: &str, item_id: &str, pointer_x: i32, pointer_y: i32) -> (i32, i32) {
    let (origin_x, origin_y) = item_origin(item_attr, item_id).unwrap_or((pointer_x, pointer_y));
    (pointer_x - origin_x, pointer_y - origin_y)
}

fn can_start_drag(event: &leptos::ev::PointerEvent) -> bool {
    event.button() == 0 && !drag_disabled() && !pointer_target_is_interactive(event)
}

/// Keeps the dragged song, medley or round under the pointer after the list moves.
#[cfg(feature = "hydrate")]
pub(super) fn preview_dragged_item(drag: ProgramDrag) {
    if !drag.dragging {
        return;
    }
    match drag.payload {
        ProgramDragKind::Entry { entry, .. } => update_dragged_preview(
            ENTRY_ATTR,
            &entry_key(entry),
            drag.x,
            drag.y,
            drag.grab_x,
            drag.grab_y,
            true,
        ),
        ProgramDragKind::Round { round_id, .. } => update_dragged_preview(
            ROUND_ATTR,
            &round_id.to_string(),
            drag.x,
            drag.y,
            drag.grab_x,
            drag.grab_y,
            true,
        ),
    }
}

pub(super) fn start_entry_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    entry: ProgramEntryRef,
    category_id: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    if !can_start_drag(event) {
        return;
    }
    drag.set(Some(PointerDrag::begin(
        ProgramDragKind::Entry { entry, category_id },
        event,
        grab_offset(
            ENTRY_ATTR,
            &entry_key(entry),
            event.client_x(),
            event.client_y(),
        ),
        false,
    )));
}

pub(super) fn start_round_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    suppress_round_edit: RwSignal<bool>,
    round_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    if !can_start_drag(event) {
        return;
    }
    suppress_round_edit.set(false);
    drag.set(Some(PointerDrag::begin(
        ProgramDragKind::Round {
            round_id,
            category_id,
        },
        event,
        grab_offset(
            ROUND_ATTR,
            &round_id.to_string(),
            event.client_x(),
            event.client_y(),
        ),
        false,
    )));
}

#[cfg(feature = "hydrate")]
pub(super) use super::drag_drop::drop_round_index_at;
pub(super) use super::drag_drop::{drop_round_on_no_round, drop_target_at};
