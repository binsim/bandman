use super::drag::DropTarget;
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use super::drag::{ENTRY_ATTR, ROUND_ATTR, category_key, entry_key};
use crate::models::ProgramEntryRef;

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
        if !round.has_attribute(ROUND_ATTR) {
            continue;
        }
        let Some(section) = round.dyn_ref::<web_sys::HtmlElement>() else {
            continue;
        };
        let bounds = section.get_bounding_client_rect();
        let top = bounds.top() as i32;
        let bottom = bounds.bottom() as i32;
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
    let dragged = dragged.to_string();
    crate::pages::list_reorder::insert_index_where(category, ROUND_ATTR, y, |round_id| {
        round_id != "none" && round_id != dragged
    })
}
