use crate::{
    models::WishlistItem,
    pages::{
        drag_session::PointerDrag,
        list_reorder::{
            animate_reorder, bump_reorder_generation, item_origin, item_tops,
            update_dragged_preview,
        },
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;

pub(super) const LIST_SELECTOR: &str = ".wishlist-medley-edit-list";
pub(super) const ITEM_ATTR: &str = "data-medley-edit-song-id";

pub(super) fn move_song(ids: &mut [uuid::Uuid], song_id: uuid::Uuid, delta: isize) {
    let Some(index) = ids.iter().position(|id| *id == song_id) else {
        return;
    };
    let target = index as isize + delta;
    if target < 0 || target >= ids.len() as isize {
        return;
    }
    ids.swap(index, target as usize);
}

pub(super) fn dragged_song_insert_index(y: i32, dragging: uuid::Uuid) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let list = document.query_selector(LIST_SELECTOR).ok().flatten()?;
        Some(crate::pages::list_reorder::insert_index_in(
            &list,
            ITEM_ATTR,
            y,
            Some(&dragging.to_string()),
        ))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (y, dragging);
        None
    }
}

#[component]
pub(super) fn MedleyEditSongRow(
    item: WishlistItem,
    drag: RwSignal<Option<PointerDrag<uuid::Uuid>>>,
    edit_song_ids: RwSignal<Vec<uuid::Uuid>>,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let song_id = item.id;
    let title = item.title.clone();
    let artist = item.artist.clone();
    let show_artist = artist.clone();
    view! {
        <div
            class="wishlist-medley-edit-row"
            class:is-pointer-dragging=move || {
                drag.get().is_some_and(|drag| drag.payload == song_id)
            }
            data-medley-edit-song-id=song_id.to_string()
            data-song-name=title.clone()
        >
            <button
                class="wishlist-medley-drag-handle"
                type="button"
                aria-label=move || tr!("wishlist-medley-drag-song")
                title=move || tr!("wishlist-medley-drag-song")
                data-testid="medley-drag-song-handle"
                disabled=move || pending.get()
                on:pointerdown=move |event: leptos::ev::PointerEvent| {
                    event.prevent_default();
                    let pointer = (event.client_x(), event.client_y());
                    let origin = item_origin(ITEM_ATTR, &song_id.to_string())
                        .unwrap_or(pointer);
                    bump_reorder_generation();
                    drag.set(Some(PointerDrag::begin(
                        song_id,
                        &event,
                        (pointer.0 - origin.0, pointer.1 - origin.1),
                        true,
                    )));
                    update_dragged_preview(
                        ITEM_ATTR,
                        &song_id.to_string(),
                        0,
                        pointer.1,
                        0,
                        pointer.1 - origin.1,
                        false,
                    );
                }
            >
                "⋮⋮"
            </button>
            <div class="wishlist-medley-order-controls">
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    aria-label=move || tr!("wishlist-medley-move-up")
                    title=move || tr!("wishlist-medley-move-up")
                    data-testid="medley-move-song-up"
                    disabled=move || {
                        pending.get()
                            || edit_song_ids
                                .get()
                                .iter()
                                .position(|id| *id == song_id)
                                == Some(0)
                    }
                    on:click=move |_| {
                        let previous = item_tops(LIST_SELECTOR, ITEM_ATTR);
                        edit_song_ids.update(|ids| move_song(ids, song_id, -1));
                        animate_reorder(previous, None, ITEM_ATTR);
                    }
                >
                    "↑"
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    aria-label=move || tr!("wishlist-medley-move-down")
                    title=move || tr!("wishlist-medley-move-down")
                    data-testid="medley-move-song-down"
                    disabled=move || {
                        pending.get()
                            || edit_song_ids.get().iter().position(|id| *id == song_id)
                                == edit_song_ids.get().len().checked_sub(1)
                    }
                    on:click=move |_| {
                        let previous = item_tops(LIST_SELECTOR, ITEM_ATTR);
                        edit_song_ids.update(|ids| move_song(ids, song_id, 1));
                        animate_reorder(previous, None, ITEM_ATTR);
                    }
                >
                    "↓"
                </button>
            </div>
            <span class="wishlist-medley-song-number">
                {move || {
                    edit_song_ids
                        .get()
                        .iter()
                        .position(|id| *id == song_id)
                        .map(|position| position + 1)
                        .unwrap_or_default()
                }}
            </span>
            <div class="wishlist-medley-edit-song">
                <h3>{title.clone()}</h3>
                <Show when=move || show_artist.is_some()>
                    <span class="wishlist-artist">{artist.clone()}</span>
                </Show>
            </div>
            <button
                class="btn btn-ghost btn-danger btn-sm"
                type="button"
                aria-label=move || tr!("wishlist-medley-remove-song")
                title=move || tr!("wishlist-medley-remove-song")
                data-testid="medley-remove-song-button"
                disabled=move || pending.get()
                on:click=move |_| edit_song_ids.update(|ids| ids.retain(|id| *id != song_id))
            >
                "×"
            </button>
        </div>
    }
}
