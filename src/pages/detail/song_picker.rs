use crate::components::drag_drop::{
    DragDropArea, DragItem, Draggable, Drop, DropTarget, Droppable, animate_reorder, item_tops,
    move_to_index,
};
use crate::components::icons::PlusIcon;
use crate::models::WishlistItem;
use crate::pages::wishlist::{
    api::wishlist_create_with_metadata,
    grouping::sort_wishlist_items,
    song_fields::SongDetailFields,
    song_suggest::{SuggestField, SuggestKind, resume_after_lookup},
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MedleySongDrag(uuid::Uuid);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MedleyList;

impl DropTarget for MedleyList {
    fn drop_key(&self) -> String {
        "medley-list".to_string()
    }
}

impl DragItem for MedleySongDrag {
    type Target = MedleyList;

    fn key(&self) -> String {
        self.0.to_string()
    }

    fn decode_target(value: &str) -> Option<Self::Target> {
        (value == "medley-list").then_some(MedleyList)
    }
}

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
    let snapshot_ids = StoredValue::new(None::<Vec<uuid::Uuid>>);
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
                    <DragDropArea
                        snapshot=move |_| {
                            snapshot_ids.set_value(Some(selected_ids.get_untracked()));
                        }
                        restore=move |_| {
                            if let Some(previous) = snapshot_ids.get_value() {
                                selected_ids.set(previous);
                            }
                        }
                        on_preview=Callback::new(move |drop: Drop<MedleySongDrag>| {
                            selected_ids.update(|ids| move_to_index(ids, drop.item.0, drop.index));
                        })
                        on_drop=Callback::new(move |drop: Drop<MedleySongDrag>| {
                            selected_ids.update(|ids| move_to_index(ids, drop.item.0, drop.index));
                            snapshot_ids.set_value(None);
                        })
                    >
                        <Droppable target=MedleyList>
                            <div
                                class="wishlist-medley-edit-list"
                                data-drop-list=""
                                data-testid="wishlist-song-picker-selected"
                            >
                                <For
                                    each=move || selected_songs.get()
                                    key=|item| item.id
                                    children=move |item| {
                                        view! {
                                            <Draggable item=MedleySongDrag(item.id) handle=true>
                                                <MedleyEditSongRow item selected_ids disabled />
                                            </Draggable>
                                        }
                                    }
                                />
                            </div>
                        </Droppable>
                    </DragDropArea>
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

#[component]
fn MedleyEditSongRow(
    item: WishlistItem,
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
            data-medley-edit-song-id=song_id.to_string()
            data-song-name=title.clone()
        >
            <button
                class="wishlist-medley-drag-handle"
                type="button"
                aria-label=move || tr!("wishlist-medley-drag-song")
                title=move || tr!("wishlist-medley-drag-song")
                data-testid="medley-drag-song-handle"
                data-drag-handle=""
                disabled=move || disabled.get()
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
                        let previous = item_tops();
                        selected_ids.update(|ids| {
                            if let Some(index) = ids.iter().position(|id| *id == song_id)
                                && index > 0
                            {
                                move_to_index(ids, song_id, index - 1);
                            }
                        });
                        animate_reorder(previous, None);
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
                        let previous = item_tops();
                        selected_ids.update(|ids| {
                            if let Some(index) = ids.iter().position(|id| *id == song_id)
                                && index + 1 < ids.len()
                            {
                                move_to_index(ids, song_id, index + 1);
                            }
                        });
                        animate_reorder(previous, None);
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
