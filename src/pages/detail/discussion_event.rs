use super::chrome::member_avatar;
use super::status::StatusBadge;
use crate::components::icons::LinkIcon;
use crate::models::{DiscussionEvent, LabelChange, WishlistStatus, parse_label_changes};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn EventRow(event: DiscussionEvent) -> impl IntoView {
    let name = event.actor_name.clone();
    view! {
        <div class="wishlist-issue-timeline-row wishlist-discussion-event" data-testid="wishlist-discussion-event">
            {member_avatar(event.actor_name.clone())}
            <p>
                <strong>{name}</strong>
                {match event.kind.as_str() {
                    "status" => status_event_view(&event.detail),
                    "song_info" => song_info_event_view(&event.detail),
                    "category" => category_event_view(&event.detail),
                    "labels" => label_event_view(&event.detail),
                    _ => event_text(&event).into_any(),
                }}
            </p>
        </div>
    }
}

fn status_event_view(detail: &str) -> AnyView {
    let status = detail
        .lines()
        .last()
        .unwrap_or(detail)
        .parse::<WishlistStatus>()
        .unwrap_or(WishlistStatus::Open);
    view! {
        {tr!("wishlist-event-status")}
        <StatusBadge status/>
    }
    .into_any()
}

fn label_event_view(detail: &str) -> AnyView {
    let changes = parse_label_changes(detail);
    if changes.is_empty() {
        return tr!("wishlist-event-labels").into_any();
    }
    let added = changes
        .iter()
        .filter(|change| change.added)
        .cloned()
        .collect::<Vec<_>>();
    let removed = changes
        .iter()
        .filter(|change| !change.added)
        .cloned()
        .collect::<Vec<_>>();
    let added_text = match added.len() {
        0 => None,
        1 => Some(tr!("wishlist-event-label-added").to_string()),
        _ => Some(tr!("wishlist-event-labels-added").to_string()),
    };
    let removed_text = match removed.len() {
        0 => None,
        1 => Some(tr!("wishlist-event-label-removed").to_string()),
        _ => Some(tr!("wishlist-event-labels-removed").to_string()),
    };
    let mixed = !added.is_empty() && !removed.is_empty();
    view! {
        {added_text}
        {added.into_iter().map(label_badge).collect_view()}
        {mixed.then(|| tr!("wishlist-event-labels-and"))}
        {removed_text}
        {removed.into_iter().map(label_badge).collect_view()}
    }
    .into_any()
}

fn label_badge(change: LabelChange) -> impl IntoView {
    view! {
        <span class="wishlist-badge wishlist-label-badge" style=format!("--label-color: {}", change.color)>
            {change.name}
        </span>
    }
}

fn event_text(event: &DiscussionEvent) -> String {
    match event.kind.as_str() {
        "title" => tr!("wishlist-event-title", {"detail" => event.detail.clone()}).to_string(),
        "description" => tr!("wishlist-event-description").to_string(),
        "medley_songs" => tr!("wishlist-event-medley-songs").to_string(),
        "program" => tr!("wishlist-event-program").to_string(),
        _ => event.detail.clone(),
    }
}

fn category_event_view(detail: &str) -> AnyView {
    let Some((from, to)) = parse_category_change(detail) else {
        return tr!("wishlist-event-category").into_any();
    };
    let from = from.map(|name| category_label(&name));
    let to = category_label(&to);
    let changed_from = from.is_some();
    view! {
        {if changed_from {
            tr!("wishlist-event-category-from")
        } else {
            tr!("wishlist-event-category")
        }}
        {from.map(|from| view! { <span class="wishlist-category-badge">{from}</span> })}
        {changed_from.then(|| tr!("wishlist-event-category-to"))}
        <span class="wishlist-category-badge">{to}</span>
    }
    .into_any()
}

fn parse_category_change(detail: &str) -> Option<(Option<String>, String)> {
    let body = detail.strip_suffix('\n')?;
    match body.split_once('\n') {
        Some((from, to)) => Some((Some(from.to_string()), to.to_string())),
        None => Some((None, body.to_string())),
    }
}

fn category_label(name: &str) -> String {
    if name.is_empty() {
        tr!("wishlist-uncategorized").to_string()
    } else {
        name.to_string()
    }
}

fn song_info_event_view(detail: &str) -> AnyView {
    let (field, value) = detail.split_once('\n').unwrap_or((detail, ""));
    let value = value.to_string();
    match (field, value.is_empty()) {
        ("link", false) => view! {
            {tr!("wishlist-event-song-info-link")}
            <a
                class="wishlist-badge wishlist-music-detail wishlist-song-link"
                href=value
                target="_blank"
                rel="noopener noreferrer"
            >
                <LinkIcon />
                {tr!("wishlist-open-link")}
            </a>
        }
        .into_any(),
        ("link", true) => tr!("wishlist-event-song-info-link-cleared").into_any(),
        ("tempo", false) => view! {
            {tr!("wishlist-event-song-info-tempo")}
            <span class="wishlist-badge wishlist-music-detail">
                {tr!("wishlist-tempo-badge", {"tempo" => value})}
            </span>
        }
        .into_any(),
        ("tempo", true) => tr!("wishlist-event-song-info-tempo-cleared").into_any(),
        ("key", false) => view! {
            {tr!("wishlist-event-song-info-key")}
            <span class="wishlist-badge wishlist-music-detail">{value}</span>
        }
        .into_any(),
        ("key", true) => tr!("wishlist-event-song-info-key-cleared").into_any(),
        _ => tr!("wishlist-event-song-info").into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_category_change;

    #[test]
    fn reads_old_and_new_category_events() {
        assert_eq!(
            parse_category_change("Party\n"),
            Some((None, "Party".to_string()))
        );
        assert_eq!(
            parse_category_change("\nParty\n"),
            Some((Some(String::new()), "Party".to_string()))
        );
    }
}
