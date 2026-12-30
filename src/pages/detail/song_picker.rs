use crate::components::icons::PlusIcon;
use crate::models::WishlistItem;
use crate::pages::{
    drag_session::{PointerDrag, listen_pointer_drag},
    list_reorder::{
        animate_reorder, bump_reorder_generation, clear_item_shifts, item_origin, item_tops,
        move_to_index, update_dragged_preview,
    },
    wishlist::{
        api::wishlist_create_with_metadata,
        grouping::sort_wishlist_items,
        song_fields::SongDetailFields,
        song_suggest::{SuggestField, SuggestKind, resume_after_lookup},
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;

const LIST_SELECTOR: &str = ".wishlist-medley-edit-list";
const ITEM_ATTR: &str = "data-medley-edit-song-id";

#[component]
pub(super) fn MedleySongPicker(
    items: RwSignal<Vec<WishlistItem>>,
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    pending: RwSignal<bool>,
    #[prop(into)] category_id: Signal<Option<uuid::Uuid>>,
    #[prop(optional)] medley_id: Option<uuid::Uuid>,
) -> impl IntoView {
    let disabled = Signal::derive(move || pending.get());
    let query = RwSignal::new(String::new());
    let new_song_title = RwSignal::new(Option::<String>::None);
    let selected_songs = Memo::new(move |_| {
        let ids = selected_ids.get();
        let songs = items.get();
        ids.into_iter()
            .filter_map(|id| songs.iter().find(|item| item.id == id).cloned())
            .collect::<Vec<_>>()
    });
    let candidates = Memo::new(move |_| {
        items
            .get()
            .into_iter()
            .filter(|item| {
                (item.medley_id.is_none() || item.medley_id == medley_id)
                    && item.program_position.is_none()
                    && !item.plan_only
            })
            .collect::<Vec<_>>()
    });
    let drag = RwSignal::new(Option::<PointerDrag<uuid::Uuid>>::None);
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
                let before = selected_ids.get_untracked();
                selected_ids.update(|ids| move_to_index(ids, from, to_index));
                if selected_ids.get_untracked() != before {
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
    let filtered_candidates = Memo::new(move |_| {
        let query = query.get().trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let selected = selected_ids.get();
        candidates
            .get()
            .into_iter()
            .filter(|item| {
                !selected.contains(&item.id)
                    && (item.title.to_lowercase().contains(&query)
                        || item
                            .artist
                            .as_deref()
                            .is_some_and(|artist| artist.to_lowercase().contains(&query)))
            })
            .collect::<Vec<_>>()
    });

    view! {
        <section
            class="wishlist-issue-comment wishlist-medley-songs-panel wishlist-song-picker"
            data-testid="wishlist-song-picker-songs"
        >
            <header class="wishlist-issue-comment-header">
                <strong>{move || tr!("wishlist-medley-songs-title")}</strong>
                <input
                    class="input"
                    type="search"
                    autocomplete="off"
                    placeholder=move || tr!("wishlist-song-search")
                    aria-label=move || tr!("wishlist-song-search")
                    prop:value=move || query.get()
                    on:input=move |event| query.set(event_target_value(&event))
                    disabled=move || disabled.get()
                    data-testid="wishlist-song-search"
                />
            </header>
            <div class="wishlist-issue-comment-body">
                <Show when=move || !selected_songs.get().is_empty()>
                    <Show when=move || { selected_songs.get().len() >= 2 }>
                        <p class="muted wishlist-medley-edit-hint-desktop">{move || tr!("wishlist-medley-edit-hint")}</p>
                        <p class="muted wishlist-medley-edit-hint-mobile">{move || tr!("wishlist-medley-edit-hint-mobile")}</p>
                    </Show>
                    <div
                        class="wishlist-medley-edit-list"
                        class:is-pointer-dragging=move || drag.get().is_some()
                        data-testid="wishlist-song-picker-selected"
                    >
                        <For
                            each=move || selected_songs.get()
                            key=|item| item.id
                            children=move |item| {
                                view! {
                                    <MedleyEditSongRow item drag selected_ids disabled />
                                }
                            }
                        />
                    </div>
                </Show>
                {move || {
                    new_song_title.get().map(|title| {
                        view! {
                            <MedleyNewSongForm
                                initial_title=title
                                category_id=category_id.get()
                                pending
                                on_created=Callback::new(move |item: WishlistItem| {
                                    let song_id = item.id;
                                    items.update(|items| {
                                        if !items.iter().any(|existing| existing.id == song_id) {
                                            items.push(item);
                                        }
                                        sort_wishlist_items(items);
                                    });
                                    selected_ids.update(|ids| {
                                        if !ids.contains(&song_id) {
                                            ids.push(song_id);
                                        }
                                    });
                                    query.set(String::new());
                                    new_song_title.set(None);
                                })
                                on_cancel=Callback::new(move |_: ()| new_song_title.set(None))
                            />
                        }
                    })
                }}
                <Show when=move || { selected_ids.get().len() < 2 }>
                    <p class="form-error" data-testid="wishlist-medley-songs-required">
                        {move || tr!("wishlist-medley-create-hint")}
                    </p>
                </Show>
                <Show when=move || !query.get().trim().is_empty()>
                    <div class="wishlist-song-picker-options" role="group" aria-label=move || tr!("wishlist-medley-select-song")>
                        <For
                            each=move || filtered_candidates.get()
                            key=|item| item.id
                            children=move |item| {
                                let item_id = item.id;
                                let title = item.title.clone();
                                let artist = item.artist.clone();
                                let show_artist = artist.clone();
                                view! {
                                    <button
                                        class="wishlist-song-picker-option"
                                        type="button"
                                        disabled=move || disabled.get()
                                        data-testid=format!("wishlist-song-picker-{item_id}")
                                        on:click=move |_| {
                                            selected_ids.update(|ids| {
                                                if !ids.contains(&item_id) {
                                                    ids.push(item_id);
                                                }
                                            });
                                            query.set(String::new());
                                        }
                                    >
                                        <PlusIcon />
                                        <span>
                                            <strong>{title.clone()}</strong>
                                            <Show when=move || show_artist.is_some()>
                                                <span class="wishlist-artist">{artist.clone()}</span>
                                            </Show>
                                        </span>
                                    </button>
                                }
                            }
                        />
                        <Show when=move || filtered_candidates.get().is_empty()>
                            <p class="muted" role="status">{move || tr!("wishlist-song-search-empty")}</p>
                        </Show>
                    </div>
                </Show>
                <Show when=move || new_song_title.get().is_none()>
                    <button
                        class="btn btn-ghost btn-sm wishlist-medley-create-song"
                        type="button"
                        disabled=move || disabled.get()
                        data-testid="medley-create-song-button"
                        on:click=move |_| {
                            new_song_title.set(Some(query.get().trim().to_string()));
                        }
                    >
                        {move || tr!("wishlist-medley-create-song")}
                    </button>
                </Show>
            </div>
        </section>
    }
}

#[component]
fn MedleyNewSongForm(
    initial_title: String,
    category_id: Option<uuid::Uuid>,
    pending: RwSignal<bool>,
    on_created: Callback<WishlistItem>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let title = RwSignal::new(initial_title);
    let artist = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let tempo = RwSignal::new(String::new());
    let musical_key = RwSignal::new(String::new());
    let lookup_pending = RwSignal::new(false);
    let busy = Signal::derive(move || pending.get() || lookup_pending.get());
    let error = RwSignal::new(Option::<String>::None);
    let create_after_lookup = RwSignal::new(false);
    let create = Callback::new(move |_: ()| {
        if pending.get() || title.get().trim().is_empty() {
            return;
        }
        if lookup_pending.get()
            && (tempo.get().trim().is_empty() || musical_key.get().trim().is_empty())
        {
            create_after_lookup.set(true);
            return;
        }
        pending.set(true);
        error.set(None);
        let title_value = title.get();
        let artist_value = artist.get();
        let link_value = link.get();
        let tempo_value = tempo.get();
        let musical_key_value = musical_key.get();
        leptos::task::spawn_local(async move {
            match wishlist_create_with_metadata(
                title_value,
                artist_value,
                link_value,
                tempo_value,
                musical_key_value,
                category_id,
                None,
            )
            .await
            {
                Ok(item) => on_created.run(item),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });
    resume_after_lookup(lookup_pending, create_after_lookup, create);

    view! {
        <form
            class="wishlist-title-edit wishlist-medley-song-title-edit wishlist-medley-new-song"
            data-testid="medley-new-song-form"
            on:submit=move |event| {
                event.prevent_default();
                create.run(());
            }
        >
            <SuggestField
                kind=SuggestKind::Title
                title
                artist
                tempo
                musical_key
                pending=lookup_pending
                error
                disabled=pending.into()
                test_id="medley-new-song-title".to_string()
                with_label=true
                required=true
            />
            <SuggestField
                kind=SuggestKind::Artist
                title
                artist
                tempo
                musical_key
                pending=lookup_pending
                error
                disabled=pending.into()
                test_id="medley-new-song-artist".to_string()
                with_label=true
            />
            <div class="wishlist-song-information-add">
                <SongDetailFields
                    title
                    artist
                    link
                    tempo
                    musical_key
                    disabled=busy
                    pending=lookup_pending
                    error
                />
            </div>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <div class="form-actions">
                <button
                    class="btn btn-primary btn-sm"
                    type="submit"
                    disabled=move || pending.get() || title.get().trim().is_empty()
                    data-testid="medley-new-song-save"
                    on:mousedown=move |event| event.prevent_default()
                >
                    {move || tr!("wishlist-medley-create-song")}
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    disabled=move || busy.get()
                    data-testid="medley-new-song-cancel"
                    on:mousedown=move |event| event.prevent_default()
                    on:click=move |_| on_cancel.run(())
                >
                    {move || tr!("admin-cancel")}
                </button>
            </div>
        </form>
    }
}

fn dragged_song_insert_index(y: i32, dragging: uuid::Uuid) -> Option<usize> {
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
fn MedleyEditSongRow(
    item: WishlistItem,
    drag: RwSignal<Option<PointerDrag<uuid::Uuid>>>,
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    disabled: Signal<bool>,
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
                disabled=move || disabled.get()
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
                        disabled.get()
                            || selected_ids
                                .get()
                                .iter()
                                .position(|id| *id == song_id)
                                == Some(0)
                    }
                    on:click=move |_| {
                        let previous = item_tops(LIST_SELECTOR, ITEM_ATTR);
                        selected_ids.update(|ids| {
                            if let Some(index) = ids.iter().position(|id| *id == song_id)
                                && index > 0
                            {
                                move_to_index(ids, song_id, index - 1);
                            }
                        });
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
                        disabled.get()
                            || selected_ids.get().iter().position(|id| *id == song_id)
                                == selected_ids.get().len().checked_sub(1)
                    }
                    on:click=move |_| {
                        let previous = item_tops(LIST_SELECTOR, ITEM_ATTR);
                        selected_ids.update(|ids| {
                            if let Some(index) = ids.iter().position(|id| *id == song_id)
                                && index + 1 < ids.len()
                            {
                                move_to_index(ids, song_id, index + 1);
                            }
                        });
                        animate_reorder(previous, None, ITEM_ATTR);
                    }
                >
                    "↓"
                </button>
            </div>
            <span class="wishlist-medley-song-number">
                {move || {
                    selected_ids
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
                disabled=move || disabled.get()
                on:click=move |_| selected_ids.update(|ids| ids.retain(|id| *id != song_id))
            >
                "×"
            </button>
        </div>
    }
}
