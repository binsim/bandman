use super::{
    api::{wishlist_detail_list, wishlist_update_medley},
    grouping::sort_wishlist_items,
    medley::{MedleyNewSongForm, WishlistSongPicker},
    medley_detail::medley_error_message,
    medley_edit_row::MedleyEditSongRow,
    medley_song_drag::{ITEM_ATTR, LIST_SELECTOR, dragged_song_insert_index},
};
use crate::{
    models::{SongMetadataSelection, WishlistItem},
    pages::{
        drag_session::{PointerDrag, listen_pointer_drag},
        list_reorder::{
            animate_reorder, bump_reorder_generation, clear_item_shifts, item_tops, move_to_index,
            update_dragged_preview,
        },
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn MedleySongsEditor(
    medley_id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    songs: Memo<Vec<WishlistItem>>,
    pending: RwSignal<bool>,
    editing: RwSignal<bool>,
) -> impl IntoView {
    let edit_song_ids = RwSignal::new(
        songs
            .get_untracked()
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
    );
    let rename_error = RwSignal::new(Option::<String>::None);
    let new_song_title = RwSignal::new(Option::<String>::None);
    let drag = RwSignal::new(Option::<PointerDrag<uuid::Uuid>>::None);
    let edit_songs = Memo::new(move |_| {
        let all_items = items.get();
        edit_song_ids
            .get()
            .into_iter()
            .filter_map(|song_id| all_items.iter().find(|item| item.id == song_id).cloned())
            .collect::<Vec<_>>()
    });
    let available_songs = Memo::new(move |_| {
        let selected = edit_song_ids.get();
        items
            .get()
            .into_iter()
            .filter(|item| {
                item.medley_id.is_none()
                    && item.program_position.is_none()
                    && !item.plan_only
                    && !selected.contains(&item.id)
            })
            .collect::<Vec<_>>()
    });
    let finish_drag = move || {
        bump_reorder_generation();
        drag.set(None);
        clear_item_shifts(LIST_SELECTOR, ITEM_ATTR);
    };
    listen_pointer_drag(
        drag,
        false,
        move |current| {
            let from = current.payload;
            if let Some(to_index) = dragged_song_insert_index(current.y, from) {
                let previous = item_tops(LIST_SELECTOR, ITEM_ATTR);
                let before = edit_song_ids.get_untracked();
                edit_song_ids.update(|ids| move_to_index(ids, from, to_index));
                if edit_song_ids.get_untracked() != before {
                    animate_reorder(previous, Some(&from.to_string()), ITEM_ATTR);
                }
            }
            update_dragged_preview(
                ITEM_ATTR,
                &from.to_string(),
                0,
                current.y,
                0,
                current.grab_y,
                false,
            );
            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            {
                let generation = crate::pages::list_reorder::reorder_generation();
                crate::pages::list_reorder::queue_microtask(move || {
                    if crate::pages::list_reorder::reorder_generation() == generation
                        && drag
                            .get_untracked()
                            .is_some_and(|drag| drag.payload == from)
                    {
                        update_dragged_preview(
                            ITEM_ATTR,
                            &from.to_string(),
                            0,
                            current.y,
                            0,
                            current.grab_y,
                            false,
                        );
                    }
                });
            }
        },
        move |_, _, _| finish_drag(),
        move |_| finish_drag(),
    );
    let cancel = Callback::new(move |_: ()| {
        rename_error.set(None);
        editing.set(false);
    });
    let save = move |_| {
        let new_name = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default();
        let ordered_ids = edit_song_ids.get();
        if new_name.is_empty() || ordered_ids.len() < 2 || pending.get() {
            return;
        }
        pending.set(true);
        rename_error.set(None);
        let creator_id = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by_id);
        let creator_name = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by.clone());
        let category = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_category.clone());
        let labels = songs
            .get_untracked()
            .first()
            .map(|item| item.medley_labels.clone())
            .unwrap_or_default();
        leptos::task::spawn_local(async move {
            match wishlist_update_medley(
                medley_id,
                ordered_ids.clone(),
                new_name.clone(),
                Some(SongMetadataSelection {
                    category_id: category.as_ref().map(|category| category.id),
                    label_ids: labels.iter().map(|label| label.id).collect(),
                }),
            )
            .await
            {
                Ok(metadata) => {
                    let song_count = ordered_ids.len() as i64;
                    items.update(|items| {
                        for item in items
                            .iter_mut()
                            .filter(|item| item.medley_id == Some(medley_id))
                        {
                            if !ordered_ids.contains(&item.id) {
                                item.medley_id = None;
                                item.medley_position = None;
                                item.medley_size = None;
                                item.medley_created_by_id = None;
                                item.medley_created_by = None;
                                item.medley_name = None;
                                item.medley_category = None;
                                item.medley_labels.clear();
                            }
                        }
                        for (position, song_id) in ordered_ids.iter().enumerate() {
                            if let Some(item) = items.iter_mut().find(|item| item.id == *song_id) {
                                item.medley_id = Some(medley_id);
                                item.medley_position = Some(position as i32);
                                item.medley_size = Some(song_count);
                                item.medley_created_by_id = creator_id;
                                item.medley_created_by = creator_name.clone();
                                item.medley_name = Some(new_name.clone());
                                item.medley_category = metadata.category.clone();
                                item.song_category = metadata.category.clone();
                                item.medley_labels = metadata.labels.clone();
                            }
                        }
                        sort_wishlist_items(items);
                    });
                    match wishlist_detail_list().await {
                        Ok(data) => items.set(data.items),
                        Err(message) => rename_error.set(Some(medley_error_message(message))),
                    }
                    editing.set(false);
                }
                Err(message) => rename_error.set(Some(medley_error_message(message))),
            }
            pending.set(false);
        });
    };

    view! {
        <section
            class="wishlist-medley-editor"
            aria-label=move || tr!("wishlist-medley-edit")
            on:keydown=move |event: leptos::ev::KeyboardEvent| {
                if event.key() == "Escape" && !pending.get() {
                    cancel.run(());
                }
            }
        >
            <header class="wishlist-medley-editor-header">
                <h2>{move || tr!("wishlist-medley-edit")}</h2>
            </header>
            <Show when=move || rename_error.get().is_some()>
                <p class="form-error" role="alert">{move || rename_error.get().unwrap_or_default()}</p>
            </Show>
            <p class="muted wishlist-medley-edit-hint-desktop">{move || tr!("wishlist-medley-edit-hint")}</p>
            <p class="muted wishlist-medley-edit-hint-mobile">{move || tr!("wishlist-medley-edit-hint-mobile")}</p>
            <div
                class="wishlist-medley-edit-list"
                class:is-pointer-dragging=move || drag.get().is_some()
            >
                <For
                    each=move || edit_songs.get()
                    key=|item| item.id
                    children=move |item| {
                        view! {
                            <MedleyEditSongRow item drag edit_song_ids pending />
                        }
                    }
                />
            </div>
            <WishlistSongPicker
                candidates=available_songs
                selected_ids=edit_song_ids
                disabled=Signal::derive(move || pending.get())
                require_query=true
                on_create_new=Callback::new(move |title: String| {
                    new_song_title.set(Some(title.trim().to_string()));
                })
            />
            {move || {
                new_song_title.get().map(|title| {
                    view! {
                        <MedleyNewSongForm
                            initial_title=title
                            category_id=songs
                                .get_untracked()
                                .first()
                                .and_then(|item| {
                                    item.medley_category.as_ref().map(|category| category.id)
                                })
                            pending
                            on_created=Callback::new(move |item: WishlistItem| {
                                let song_id = item.id;
                                items.update(|items| {
                                    if !items.iter().any(|existing| existing.id == song_id) {
                                        items.push(item);
                                    }
                                    sort_wishlist_items(items);
                                });
                                edit_song_ids.update(|ids| {
                                    if !ids.contains(&song_id) {
                                        ids.push(song_id);
                                    }
                                });
                                new_song_title.set(None);
                            })
                            on_cancel=Callback::new(move |_: ()| new_song_title.set(None))
                        />
                    }
                })
            }}
            <div class="wishlist-medley-editor-actions">
                <button
                    class="btn btn-primary btn-sm"
                    type="button"
                    on:click=save
                    disabled=move || pending.get() || edit_song_ids.get().len() < 2
                    data-testid="medley-save-button"
                >
                    {move || if pending.get() { tr!("wishlist-medley-saving-changes") } else { tr!("admin-save-changes") }}
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    on:click=move |_| cancel.run(())
                    disabled=move || pending.get()
                    data-testid="medley-cancel-button"
                >
                    {move || tr!("admin-cancel")}
                </button>
            </div>
        </section>
    }
}
