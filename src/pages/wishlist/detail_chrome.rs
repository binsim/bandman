use leptos::prelude::*;
use leptos_fluent::tr;

pub(super) fn member_initial(name: &str) -> String {
    name.chars()
        .next()
        .unwrap_or('B')
        .to_uppercase()
        .to_string()
}

#[component]
pub(super) fn WishlistDiscussionPanel(initial: String) -> impl IntoView {
    view! {
        <div class="wishlist-issue-timeline-row">
            <span class="wishlist-issue-avatar wishlist-issue-timeline-avatar" aria-hidden="true">
                {initial}
            </span>
            <section class="wishlist-issue-comment wishlist-discussion-panel" data-testid="wishlist-discussion-panel">
                <header class="wishlist-issue-comment-header">
                    <strong>{move || tr!("wishlist-discussion-title")}</strong>
                </header>
                <div class="wishlist-issue-comment-body">
                    <p class="muted">{move || tr!("wishlist-discussion-unavailable")}</p>
                </div>
            </section>
        </div>
    }
}

#[component]
pub(super) fn WishlistPdfPanel() -> impl IntoView {
    view! {
        <section class="wishlist-issue-sidebar-section wishlist-pdf-panel" data-testid="wishlist-pdf-panel">
            <header>
                <h2>{move || tr!("wishlist-pdf-title")}</h2>
            </header>
            <p class="muted">{move || tr!("wishlist-pdf-unavailable")}</p>
        </section>
    }
}
