use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_query_map;

/// Where the back link, delete, and disband should return to.
pub(super) fn detail_return() -> (String, String) {
    match from_page().as_deref() {
        Some("plan") => ("/plan".to_string(), tr!("plan-back").to_string()),
        Some("program") => ("/".to_string(), tr!("program-back").to_string()),
        _ => (
            "/wishlist".to_string(),
            tr!("wishlist-back-to-board").to_string(),
        ),
    }
}

pub(super) fn program_return_path() -> String {
    match from_page().as_deref() {
        Some("plan") => "/plan".to_string(),
        _ => "/".to_string(),
    }
}

pub(super) fn detail_query() -> String {
    match from_page().as_deref() {
        Some("plan") => "?from=plan".to_string(),
        Some("program") => "?from=program".to_string(),
        _ => String::new(),
    }
}

fn from_page() -> Option<String> {
    use_query_map().with(|query| query.get("from").map(|value| value.to_string()))
}
