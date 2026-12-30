use crate::models::SongMetadataAssignment;
use leptos::prelude::*;

#[component]
pub(crate) fn SongMetadataBadges(assignment: Signal<SongMetadataAssignment>) -> impl IntoView {
    view! {
        <Show when=move || !assignment.get().labels.is_empty()>
            <div class="wishlist-metadata-badges">
            <For
                each=move || assignment.get().labels
                key=|label| label.id
                children=move |label| view! {
                    <span
                        class="wishlist-badge wishlist-label-badge"
                        style=move || format!("--label-color: {}", label.color)
                    >
                        {label.name}
                    </span>
                }
            />
            </div>
        </Show>
    }
}
