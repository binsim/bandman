#[cfg(feature = "hydrate")]
use crate::pages::list_reorder::update_dragged_preview;
use crate::{
    models::ProgramEntryRef,
    pages::{
        list_reorder::item_origin,
        pointer_drag::{drag_disabled, pointer_target_is_interactive},
    },
};
use leptos::prelude::*;

pub(super) const ENTRY_ATTR: &str = "data-program-entry";
pub(super) const ROUND_ATTR: &str = "data-program-round";

/// A program entry being dragged with the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EntryDrag {
    pub(super) entry: ProgramEntryRef,
    pub(super) category_id: Option<uuid::Uuid>,
    pub(super) pointer_id: i32,
    pub(super) start_x: i32,
    pub(super) start_y: i32,
    pub(super) grab_x: i32,
    pub(super) grab_y: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) dragging: bool,
}

/// A round being dragged with the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RoundDrag {
    pub(super) round_id: uuid::Uuid,
    pub(super) category_id: Option<uuid::Uuid>,
    pub(super) pointer_id: i32,
    pub(super) start_x: i32,
    pub(super) start_y: i32,
    pub(super) grab_x: i32,
    pub(super) grab_y: i32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) dragging: bool,
}

/// The current program drag: a song or medley, or a whole round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ProgramDrag {
    Entry(EntryDrag),
    Round(RoundDrag),
}

impl ProgramDrag {
    #[cfg(feature = "hydrate")]
    pub(super) fn pointer_id(self) -> i32 {
        match self {
            Self::Entry(drag) => drag.pointer_id,
            Self::Round(drag) => drag.pointer_id,
        }
    }

    pub(super) fn dragging(self) -> bool {
        match self {
            Self::Entry(drag) => drag.dragging,
            Self::Round(drag) => drag.dragging,
        }
    }

    #[cfg(feature = "hydrate")]
    pub(super) fn start(self) -> (i32, i32) {
        match self {
            Self::Entry(drag) => (drag.start_x, drag.start_y),
            Self::Round(drag) => (drag.start_x, drag.start_y),
        }
    }

    #[cfg(feature = "hydrate")]
    pub(super) fn moved(self, x: i32, y: i32, dragging: bool) -> Self {
        match self {
            Self::Entry(mut drag) => {
                drag.x = x;
                drag.y = y;
                drag.dragging = dragging;
                Self::Entry(drag)
            }
            Self::Round(mut drag) => {
                drag.x = x;
                drag.y = y;
                drag.dragging = dragging;
                Self::Round(drag)
            }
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

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn parse_entry_key(key: &str) -> Option<ProgramEntryRef> {
    if let Some(id) = key.strip_prefix("song-") {
        uuid::Uuid::parse_str(id).ok().map(ProgramEntryRef::Song)
    } else {
        key.strip_prefix("medley-")
            .and_then(|id| uuid::Uuid::parse_str(id).ok())
            .map(ProgramEntryRef::Medley)
    }
}

pub(super) fn category_key(category_id: Option<uuid::Uuid>) -> String {
    category_id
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

/// Keeps the dragged song, medley or round under the pointer after the list moves.
#[cfg(feature = "hydrate")]
pub(super) fn preview_dragged_item(drag: ProgramDrag) {
    match drag {
        ProgramDrag::Entry(drag) if drag.dragging => update_dragged_preview(
            ENTRY_ATTR,
            &entry_key(drag.entry),
            drag.x,
            drag.y,
            drag.grab_x,
            drag.grab_y,
            true,
        ),
        ProgramDrag::Round(drag) if drag.dragging => update_dragged_preview(
            ROUND_ATTR,
            &drag.round_id.to_string(),
            drag.x,
            drag.y,
            drag.grab_x,
            drag.grab_y,
            true,
        ),
        _ => {}
    }
}

pub(super) fn start_entry_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    entry: ProgramEntryRef,
    category_id: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    if event.button() != 0 || drag_disabled() || pointer_target_is_interactive(event) {
        return;
    }
    let (grab_x, grab_y) = grab_offset(
        ENTRY_ATTR,
        &entry_key(entry),
        event.client_x(),
        event.client_y(),
    );
    drag.set(Some(ProgramDrag::Entry(EntryDrag {
        entry,
        category_id,
        pointer_id: event.pointer_id(),
        start_x: event.client_x(),
        start_y: event.client_y(),
        grab_x,
        grab_y,
        x: event.client_x(),
        y: event.client_y(),
        dragging: false,
    })));
}

pub(super) fn start_round_drag(
    drag: RwSignal<Option<ProgramDrag>>,
    suppress_round_edit: RwSignal<bool>,
    round_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    if event.button() != 0 || drag_disabled() || pointer_target_is_interactive(event) {
        return;
    }
    suppress_round_edit.set(false);
    let (grab_x, grab_y) = grab_offset(
        ROUND_ATTR,
        &round_id.to_string(),
        event.client_x(),
        event.client_y(),
    );
    drag.set(Some(ProgramDrag::Round(RoundDrag {
        round_id,
        category_id,
        pointer_id: event.pointer_id(),
        start_x: event.client_x(),
        start_y: event.client_y(),
        grab_x,
        grab_y,
        x: event.client_x(),
        y: event.client_y(),
        dragging: false,
    })));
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
        use wasm_bindgen::JsCast;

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
        // Entry rows sit directly inside the round's entry list.
        let list = area
            .query_selector(".program-round-entries")
            .ok()
            .flatten()?;
        let mut index = 0;
        let mut row = list.first_element_child();
        while let Some(current) = row {
            row = current.next_element_sibling();
            if current
                .get_attribute("data-program-entry")
                .as_deref()
                .and_then(parse_entry_key)
                == Some(dragged)
            {
                continue;
            }
            let Some(entry_key) = current.get_attribute(ENTRY_ATTR) else {
                continue;
            };
            let Some((_, top)) = item_origin(ENTRY_ATTR, &entry_key) else {
                continue;
            };
            let height = current
                .dyn_ref::<web_sys::HtmlElement>()
                .map(|row| row.offset_height())
                .unwrap_or(0);
            if f64::from(y) > f64::from(top) + f64::from(height) / 2.0 {
                index += 1;
            }
        }
        Some(DropTarget {
            round_id,
            index,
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
        use wasm_bindgen::JsCast;

        let document = web_sys::window()?.document()?;
        let category_key = category_key(category_id);
        let element = document.element_from_point(x as f32, y as f32)?;
        let category = element
            .closest(&format!(
                "[data-program-category=\"{category_key}\"][data-testid=\"program-category\"]"
            ))
            .ok()
            .flatten()?;
        let mut index = 0;
        let mut child = category.first_element_child();
        while let Some(round) = child {
            child = round.next_element_sibling();
            let Some(round_id) = round
                .get_attribute("data-program-round")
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
        Some(index)
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (x, y, category_id, dragged);
        None
    }
}
