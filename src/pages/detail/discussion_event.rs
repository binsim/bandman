use super::chrome::{member_avatar_style, member_initial};
use crate::components::icons::LinkIcon;
use crate::models::DiscussionEvent;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn EventRow(event: DiscussionEvent) -> impl IntoView {
    let initial = member_initial(&event.actor_name);
    let avatar_style = member_avatar_style(&event.actor_name);
    view! {
        <div class="wishlist-issue-timeline-row wishlist-discussion-event" data-testid="wishlist-discussion-event">
            <span class="wishlist-issue-avatar" style=avatar_style aria-hidden="true">{initial}</span>
            <EventBody event/>
        </div>
    }
}

#[component]
fn EventBody(event: DiscussionEvent) -> impl IntoView {
    let name = event.actor_name.clone();
    match event.kind.as_str() {
        "status" => {
            let status = status_event_value(&event.detail).to_string();
            view! {
                <p>
                    <strong>{name}</strong>
                    {tr!("wishlist-event-status")}
                    <span
                        class="wishlist-issue-state"
                        class:is-in-progress=status == "in_progress"
                        class:is-ready=status == "ready"
                        class:is-rejected=status == "rejected"
                    >
                        <span aria-hidden="true"></span>
                        {status_event_label(&status)}
                    </span>
                </p>
            }
            .into_any()
        }
        "song_info" => song_info_event_view(&name, &event.detail),
        "category" => category_event_view(&name, &event.detail),
        "labels" => label_event_view(&name, &event.detail),
        _ => view! {
            <p>
                <strong>{name.clone()}</strong>
                {event_text(&event)}
            </p>
        }
        .into_any(),
    }
}

fn label_event_view(name: &str, detail: &str) -> AnyView {
    let changes = parse_label_changes(detail);
    if changes.is_empty() {
        return view! {
            <p>
                <strong>{name.to_string()}</strong>
                {tr!("wishlist-event-labels")}
            </p>
        }
        .into_any();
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
    let added_count = added.len();
    let removed_count = removed.len();
    let added_text = if added_count == 1 {
        tr!("wishlist-event-label-added").to_string()
    } else {
        tr!("wishlist-event-labels-added").to_string()
    };
    let removed_text = if removed_count == 1 {
        tr!("wishlist-event-label-removed").to_string()
    } else {
        tr!("wishlist-event-labels-removed").to_string()
    };
    view! {
        <p>
            <strong>{name.to_string()}</strong>
            {(added_count > 0).then_some(added_text)}
            {added.into_iter().map(label_badge).collect_view()}
            {(added_count > 0 && removed_count > 0)
                .then(|| tr!("wishlist-event-labels-and").to_string())}
            {(removed_count > 0).then_some(removed_text)}
            {removed.into_iter().map(label_badge).collect_view()}
        </p>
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

#[derive(Clone)]
struct LabelChange {
    added: bool,
    name: String,
    color: String,
}

fn parse_label_changes(detail: &str) -> Vec<LabelChange> {
    let parts = detail.split('\n').collect::<Vec<_>>();
    if parts.len() < 3 || !parts.len().is_multiple_of(3) {
        return Vec::new();
    }
    parts
        .chunks(3)
        .map(|chunk| {
            let added = match chunk[0] {
                "added" => true,
                "removed" => false,
                _ => return None,
            };
            Some(LabelChange {
                added,
                name: chunk[1].to_string(),
                color: chunk[2].to_string(),
            })
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn event_text(event: &DiscussionEvent) -> String {
    let detail = event.detail.clone();
    match event.kind.as_str() {
        "title" => tr!("wishlist-event-title", {"detail" => detail}).to_string(),
        "description" => tr!("wishlist-event-description").to_string(),
        "song_info" => song_info_event_text(&detail),
        "category" => tr!("wishlist-event-category").to_string(),
        "medley_songs" => tr!("wishlist-event-medley-songs").to_string(),
        "program" => tr!("wishlist-event-program").to_string(),
        _ => detail,
    }
}

fn category_event_view(name: &str, detail: &str) -> AnyView {
    let Some((from, to)) = parse_category_change(detail) else {
        return view! {
            <p>
                <strong>{name.to_string()}</strong>
                {tr!("wishlist-event-category")}
            </p>
        }
        .into_any();
    };
    let to = category_label(&to);
    match from {
        Some(from) => {
            let from = category_label(&from);
            view! {
                <p>
                    <strong>{name.to_string()}</strong>
                    {tr!("wishlist-event-category-from")}
                    <span class="wishlist-category-badge">{from}</span>
                    {tr!("wishlist-event-category-to")}
                    <span class="wishlist-category-badge">{to}</span>
                </p>
            }
            .into_any()
        }
        None => view! {
            <p>
                <strong>{name.to_string()}</strong>
                {tr!("wishlist-event-category")}
                <span class="wishlist-category-badge">{to}</span>
            </p>
        }
        .into_any(),
    }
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

fn song_info_event_view(name: &str, detail: &str) -> AnyView {
    let mut parts = detail.splitn(2, '\n');
    let field = parts.next().unwrap_or_default();
    let value = parts.next().unwrap_or_default().to_string();
    match (field, value.is_empty()) {
        ("link", false) => view! {
            <p>
                <strong>{name.to_string()}</strong>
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
            </p>
        }
        .into_any(),
        ("tempo", false) => view! {
            <p>
                <strong>{name.to_string()}</strong>
                {tr!("wishlist-event-song-info-tempo")}
                <span class="wishlist-badge wishlist-music-detail">
                    {tr!("wishlist-tempo-badge", {"tempo" => value})}
                </span>
            </p>
        }
        .into_any(),
        ("key", false) => view! {
            <p>
                <strong>{name.to_string()}</strong>
                {tr!("wishlist-event-song-info-key")}
                <span class="wishlist-badge wishlist-music-detail">{value}</span>
            </p>
        }
        .into_any(),
        _ => view! {
            <p>
                <strong>{name.to_string()}</strong>
                {song_info_event_text(detail)}
            </p>
        }
        .into_any(),
    }
}

fn song_info_event_text(detail: &str) -> String {
    let mut parts = detail.splitn(2, '\n');
    let field = parts.next().unwrap_or_default();
    let value = parts.next().unwrap_or_default();
    match (field, value.is_empty()) {
        ("link", true) => tr!("wishlist-event-song-info-link-cleared").to_string(),
        ("tempo", true) => tr!("wishlist-event-song-info-tempo-cleared").to_string(),
        ("key", true) => tr!("wishlist-event-song-info-key-cleared").to_string(),
        _ => tr!("wishlist-event-song-info").to_string(),
    }
}

fn status_event_value(detail: &str) -> &str {
    detail
        .rsplit_once('\n')
        .map(|(_, status)| status)
        .unwrap_or(detail)
}

fn status_event_label(detail: &str) -> String {
    match detail {
        "in_progress" => tr!("wishlist-issue-in-progress").to_string(),
        "ready" => tr!("wishlist-issue-ready").to_string(),
        "rejected" => tr!("wishlist-issue-rejected").to_string(),
        _ => tr!("wishlist-issue-open").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_category_change, parse_label_changes};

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

    #[test]
    fn reads_one_or_more_label_changes() {
        let changes = parse_label_changes("added\nParty\n#111111\nremoved\nBallad\n#222222");
        assert_eq!(changes.len(), 2);
        assert!(changes[0].added);
        assert_eq!(changes[1].name, "Ballad");
    }
}
