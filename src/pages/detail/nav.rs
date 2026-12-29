use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_query_map;

/// Where the back link, delete, and disband should return to.
pub(super) fn detail_return() -> (&'static str, String) {
    match from_page().as_deref() {
        Some("plan") => ("/plan", tr!("plan-back").to_string()),
        Some("program") => ("/", tr!("program-back").to_string()),
        _ => ("/wishlist", tr!("wishlist-back-to-board").to_string()),
    }
}

pub(super) fn program_return_path() -> &'static str {
    match from_page().as_deref() {
        Some("plan") => "/plan",
        _ => "/",
    }
}

pub(super) fn detail_query() -> &'static str {
    match from_page().as_deref() {
        Some("plan") => "?from=plan",
        Some("program") => "?from=program",
        _ => "",
    }
}

fn from_page() -> Option<String> {
    use_query_map().with(|query| query.get("from").map(|value| value.to_string()))
}
