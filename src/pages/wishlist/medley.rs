use super::{
    cards::MedleyCardInner,
    listing::{pointer_drag_transform, start_pointer_drag},
};
use crate::models::WishlistItem;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[component]
pub(super) fn WishlistMedley(id: uuid::Uuid, items: RwSignal<Vec<WishlistItem>>) -> AnyView {
    let songs = Memo::new(move |_| {
        let mut songs: Vec<_> = items
            .get()
            .into_iter()
            .filter(|item| item.medley_id == Some(id))
            .collect();
        songs.sort_by_key(|item| item.medley_position);
        songs
    });
    let pointer_drag = expect_context::<RwSignal<Option<super::listing::PointerDragState>>>();
    let navigate = use_navigate();
    let medley_name = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default()
    });
    let representative_song_id = Memo::new(move |_| songs.get().first().map(|song| song.id));
    let drag_transform = pointer_drag_transform(
        pointer_drag,
        representative_song_id.get_untracked().unwrap_or_default(),
    );
    view! {
        <section
            class="wishlist-medley"
            class:is-pointer-draggable=move || representative_song_id.get().is_some()
            class:is-pointer-dragging=move || {
                pointer_drag
                    .get()
                    .is_some_and(|drag| {
                        representative_song_id.get() == Some(drag.payload.item_id) && drag.dragging
                    })
            }
            style:transform=move || drag_transform.get()
            on:pointerdown=move |event: leptos::ev::PointerEvent| {
                if let Some(item_id) = representative_song_id.get_untracked() {
                    let source_category = songs
                        .get_untracked()
                        .first()
                        .and_then(|item| item.medley_category.as_ref().map(|category| category.id));
                    start_pointer_drag(pointer_drag, item_id, source_category, &event);
                }
            }
            on:dragstart=move |event: leptos::ev::DragEvent| event.prevent_default()
            on:click=move |event: leptos::ev::MouseEvent| {
                if !crate::pages::drag_session::click_target_is_interactive(&event) {
                    navigate(&format!("/medley/{id}"), Default::default());
                }
            }
            data-testid="wishlist-medley"
            data-medley-name=move || medley_name
        >
            <MedleyCardInner songs=songs.into() href=format!("/medley/{id}")/>
            <Show when=move || {
                songs
                    .get()
                    .first()
                    .is_some_and(|song| song.status == crate::models::WishlistStatus::InProgress)
            }>
                <span class="badge wishlist-status-badge" data-testid="wishlist-status-in-progress">
                    {move || tr!("wishlist-issue-in-progress")}
                </span>
            </Show>
            <Show when=move || {
                songs
                    .get()
                    .first()
                    .is_some_and(|song| song.status == crate::models::WishlistStatus::Ready)
            }>
                <span class="badge wishlist-status-badge is-ready" data-testid="wishlist-status-ready">
                    {move || tr!("wishlist-issue-ready")}
                </span>
            </Show>
        </section>
    }
    .into_any()
}
