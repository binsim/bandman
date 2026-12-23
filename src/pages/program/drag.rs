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

/// Finds the round area under the pointer and the index where the entry would land.
pub(super) fn drop_target_at(
    x: i32,
    y: i32,
    category_id: Option<uuid::Uuid>,
    dragged: ProgramEntryRef,
) -> Option<DropTarget> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let category_key = category_key(category_id);
        let element = document.element_from_point(x as f32, y as f32)?;
        if element
            .closest(&format!(
                "[data-program-new-round][data-program-category=\"{category_key}\"]"
            ))
            .ok()
            .flatten()
            .is_some()
        {
            return Some(DropTarget {
                round_id: None,
                index: 0,
                new_round: true,
            });
        }
        let area = match element
            .closest(&format!(
                "[data-program-round][data-program-category=\"{category_key}\"]"
            ))
            .ok()
            .flatten()
        {
            Some(area) => area,
            None => nearest_round(&element, &category_key, y)?,
        };
        let round_id = area
            .get_attribute("data-program-round")
            .filter(|value| value != "none")
            .and_then(|value| uuid::Uuid::parse_str(&value).ok());
        let list = area
            .query_selector(".program-round-entries")
            .ok()
            .flatten()?;
        Some(DropTarget {
            round_id,
            index: crate::pages::list_reorder::insert_index_in(
                &list,
                ENTRY_ATTR,
                y,
                Some(&entry_key(dragged)),
            ),
            new_round: false,
        })
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id, dragged);
        None
    }
}

/// Round in the same category whose vertical span is closest to the pointer.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn nearest_round(
    element: &web_sys::Element,
    category_key: &str,
    y: i32,
) -> Option<web_sys::Element> {
    use wasm_bindgen::JsCast;

    let category = element
        .closest(&format!(
            "[data-testid=\"program-category\"][data-program-category=\"{category_key}\"]"
        ))
        .ok()
        .flatten()?;
    let mut best: Option<(i32, web_sys::Element)> = None;
    let mut child = category.first_element_child();
    while let Some(round) = child {
        child = round.next_element_sibling();
        let Some(round_key) = round.get_attribute(ROUND_ATTR) else {
            continue;
        };
        let Some(section) = round.dyn_ref::<web_sys::HtmlElement>() else {
            continue;
        };
        let Some((_, top)) = item_origin(ROUND_ATTR, &round_key) else {
            continue;
        };
        let bottom = top + section.offset_height();
        let distance = if y < top {
            top - y
        } else if y > bottom {
            y - bottom
        } else {
            0
        };
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((distance, round));
        }
    }
    best.map(|(_, round)| round)
}

/// True when the pointer is over the "no round" area of the same category.
pub(super) fn drop_round_on_no_round(x: i32, y: i32, category_id: Option<uuid::Uuid>) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return false;
        };
        let Some(element) = document.element_from_point(x as f32, y as f32) else {
            return false;
        };
        let category_key = category_key(category_id);
        element
            .closest(&format!(
                "[data-program-round=\"none\"][data-program-category=\"{category_key}\"]"
            ))
            .ok()
            .flatten()
            .is_some()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id);
        false
    }
}

/// Index where the dragged round would land in its category.
#[cfg(feature = "hydrate")]
pub(super) fn drop_round_index_at(
    x: i32,
    y: i32,
    category_id: Option<uuid::Uuid>,
    dragged: uuid::Uuid,
) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let category_key = category_key(category_id);
        let element = document.element_from_point(x as f32, y as f32)?;
        let category = element
            .closest(&format!(
                "[data-program-category=\"{category_key}\"][data-testid=\"program-category\"]"
            ))
            .ok()
            .flatten()?;
        Some(round_insert_index(&category, y, dragged))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id, dragged);
        None
    }
}

/// Like `insert_index_in`, but ignores the "no round" area.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn round_insert_index(category: &web_sys::Element, y: i32, dragged: uuid::Uuid) -> usize {
    use wasm_bindgen::JsCast;

    let mut index = 0;
    let mut child = category.first_element_child();
    while let Some(round) = child {
        child = round.next_element_sibling();
        let Some(round_id) = round
            .get_attribute(ROUND_ATTR)
            .filter(|value| value != "none")
            .and_then(|value| uuid::Uuid::parse_str(&value).ok())
        else {
            continue;
        };
        if round_id == dragged {
            continue;
        }
        let Some((_, top)) = item_origin(ROUND_ATTR, &round_id.to_string()) else {
            continue;
        };
        let height = round
            .dyn_ref::<web_sys::HtmlElement>()
            .map(|section| section.offset_height())
            .unwrap_or(0);
        if f64::from(y) > f64::from(top) + f64::from(height) / 2.0 {
            index += 1;
        }
    }
    index
}
