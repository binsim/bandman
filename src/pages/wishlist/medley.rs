use super::{cards::MedleyCardInner, listing::WishlistDrag};
use crate::components::drag_drop::{Draggable, click_target_is_interactive};
use crate::models::WishlistItem;
use leptos::prelude::*;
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
    let navigate = use_navigate();
    let medley_name = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default()
    });
    let representative_song_id = Memo::new(move |_| songs.get().first().map(|song| song.id));
    view! {
        {move || {
            let song_id = representative_song_id.get().unwrap_or_default();
            let navigate = navigate.clone();
            view! {
                <Draggable item=WishlistDrag(song_id)>
                    <section
                        class="wishlist-medley"
                        on:click=move |event: leptos::ev::MouseEvent| {
                            if !click_target_is_interactive(&event) {
                                navigate(&format!("/medley/{id}"), Default::default());
                            }
                        }
                        data-testid="wishlist-medley"
                        data-medley-name=move || medley_name.get()
                    >
                        <MedleyCardInner songs=songs.into() href=format!("/medley/{id}")/>
                    </section>
                </Draggable>
            }
        }}
    }
    .into_any()
}
