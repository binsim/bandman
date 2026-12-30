use super::{
    add_dialog::WishlistAddDialog,
    api::{wishlist_create_with_metadata, wishlist_move_category},
    grouping::sort_wishlist_items,
    metadata::SongLabelPicker,
    song_lookup::SongFeatureLookupButton,
    song_suggest::{SuggestField, SuggestKind},
};
use crate::models::wishlist_musical_keys;
use crate::{
    components::layout::PopupModal,
    models::{SongMetadataOptions, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn WishlistSongFields(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    link: RwSignal<String>,
    tempo: RwSignal<String>,
    musical_key: RwSignal<String>,
    #[prop(optional, into)] disabled: Option<Signal<bool>>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    #[prop(optional)] test_id_prefix: Option<&'static str>,
) -> impl IntoView {
    let is_disabled = disabled.unwrap_or_else(|| Signal::derive(|| false));
    let locked = Signal::derive(move || is_disabled.get() || pending.get());
    let title_test_id = match test_id_prefix {
        Some(prefix) => format!("{prefix}-title"),
        None => "add-song-name".to_string(),
    };
    let artist_test_id = match test_id_prefix {
        Some(prefix) => format!("{prefix}-artist"),
        None => "wishlist-artist".to_string(),
    };
    let link_test_id = match test_id_prefix {
        Some(prefix) => format!("{prefix}-link"),
        None => "wishlist-link".to_string(),
    };
    let tempo_test_id = match test_id_prefix {
        Some(prefix) => format!("{prefix}-tempo"),
        None => "wishlist-tempo".to_string(),
    };
    let key_test_id = match test_id_prefix {
        Some(prefix) => format!("{prefix}-key"),
        None => "wishlist-key".to_string(),
    };
    let lookup_test_id = match test_id_prefix {
        Some("medley-new-song") => "medley-new-song-lookup-features",
        _ => "wishlist-lookup-features",
    };
    let key_options = wishlist_musical_keys()
        .map(|key| {
            let value = key.clone();
            view! { <option value=value>{key}</option> }
        })
        .collect_view();

    view! {
        <div class="form-fields">
            <SuggestField
                kind=SuggestKind::Title
                title
                artist
                tempo
                musical_key
                pending
                error
                disabled=locked
                test_id=title_test_id
                with_label=true
                with_placeholders=true
                required=true
            />
            <SuggestField
                kind=SuggestKind::Artist
                title
                artist
                tempo
                musical_key
                pending
                error
                disabled=locked
                test_id=artist_test_id
                with_label=true
                with_placeholders=true
            />
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-link-label")}</span>
                <input
                    class="input"
                    data-testid=link_test_id
                    type="url"
                    maxlength="2048"
                    placeholder="https://"
                    prop:value=move || link.get()
                    on:input=move |event| link.set(event_target_value(&event))
                    disabled=move || locked.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-tempo-label")}</span>
                <input
                    class="input"
                    data-testid=tempo_test_id
                    type="number"
                    min="20"
                    max="300"
                    step="1"
                    placeholder="120"
                    prop:value=move || tempo.get()
                    on:input=move |event| tempo.set(event_target_value(&event))
                    disabled=move || locked.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-key-label")}</span>
                <select
                    class="input"
                    data-testid=key_test_id
                    prop:value=move || musical_key.get()
                    on:change=move |event| musical_key.set(event_target_value(&event))
                    disabled=move || locked.get()
                >
                    <option value="">{move || tr!("wishlist-key-unknown")}</option>
                    {key_options}
                </select>
            </label>
            <SongFeatureLookupButton
                title=title.into()
                artist=artist.into()
                tempo
                musical_key
                disabled=is_disabled
                pending
                error
                test_id=lookup_test_id
            />
        </div>
    }
}

#[component]
pub(super) fn CreateSong(
    items: RwSignal<Vec<WishlistItem>>,
    on_created: Callback<WishlistItem>,
    medley_pending: RwSignal<bool>,
    category_id: Option<uuid::Uuid>,
    trigger_test_id: String,
) -> impl IntoView {
    let title = RwSignal::new(String::new());
    let artist = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let tempo = RwSignal::new(String::new());
    let musical_key = RwSignal::new(String::new());
    let default_category_id = category_id;
    let category_id = RwSignal::new(default_category_id);
    let open = RwSignal::new(false);
    let label_ids = RwSignal::new(Vec::<uuid::Uuid>::new());
    let metadata_open = RwSignal::new(false);
    let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
    let has_metadata_options = Memo::new(move |_| {
        let options = metadata_options.get();
        !options.labels.is_empty()
    });
    let selected_metadata_count = Memo::new(move |_| label_ids.get().len());
    let pending = RwSignal::new(false);
    let lookup_pending = RwSignal::new(false);
    let busy = Signal::derive(move || pending.get() || lookup_pending.get());
    let metadata_escape_listener = window_event_listener(
        leptos::ev::keydown,
        move |event: leptos::ev::KeyboardEvent| {
            if event.key() == "Escape" && metadata_open.get() && !pending.get() {
                metadata_open.set(false);
            }
        },
    );
    on_cleanup(move || metadata_escape_listener.remove());
    let error = RwSignal::new(Option::<String>::None);
    let matching_title = Memo::new(move |_| has_matching_title(title, artist, items));
    let existing_search = RwSignal::new(String::new());
    let matching_existing_songs = Memo::new(move |_| {
        let query = existing_search.get().trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }

        items
            .get()
            .into_iter()
            .filter(|item| {
                item.medley_id.is_none()
                    && item.song_category.as_ref().map(|category| category.id)
                        != default_category_id
                    && (item.title.to_lowercase().contains(&query)
                        || item
                            .artist
                            .as_deref()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&query))
            })
            .take(30)
            .collect::<Vec<_>>()
    });

    let move_existing_song = move |item_id: uuid::Uuid| {
        if busy.get() || medley_pending.get() {
            return;
        }
        pending.set(true);
        medley_pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_move_category(item_id, default_category_id).await {
                Ok(()) => {
                    let category = metadata_options
                        .get_untracked()
                        .categories
                        .into_iter()
                        .find(|category| Some(category.id) == default_category_id);
                    items.update(|items| {
                        let medley_id = items
                            .iter()
                            .find(|item| item.id == item_id)
                            .and_then(|item| item.medley_id);
                        for item in items.iter_mut().filter(|item| {
                            item.id == item_id
                                || medley_id.is_some_and(|id| item.medley_id == Some(id))
                        }) {
                            item.song_category = category.clone();
                            if item.medley_id.is_some() {
                                item.medley_category = category.clone();
                            }
                        }
                        sort_wishlist_items(items);
                    });
                    existing_search.set(String::new());
                    open.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
            medley_pending.set(false);
        });
    };

    let on_create = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if busy.get() || matching_title.get() == Some(true) {
            return;
        }
        let title_value = title.get().trim().to_string();
        let artist_value = artist.get().trim().to_string();
        let link_value = link.get().trim().to_string();
        let tempo_value = tempo.get();
        let musical_key_value = musical_key.get();
        let category_id_value = category_id.get();
        let label_ids_value = label_ids.get();

        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_create_with_metadata(
                title_value,
                artist_value,
                link_value,
                tempo_value,
                musical_key_value,
                category_id_value,
                Some(label_ids_value),
            )
            .await
            {
                Ok(item) => {
                    title.set(String::new());
                    artist.set(String::new());
                    link.set(String::new());
                    tempo.set(String::new());
                    musical_key.set(String::new());
                    category_id.set(default_category_id);
                    label_ids.set(Vec::new());
                    metadata_open.set(false);
                    on_created.run(item);
                    open.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    let close_dialog = Callback::new(move |_: ()| {
        if !busy.get() {
            metadata_open.set(false);
            open.set(false);
        }
    });
    view! {
        <button
            class="btn btn-ghost btn-sm wishlist-add-song-column"
            type="button"
            aria-haspopup="dialog"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| open.set(true)
            disabled=move || pending.get()
            data-testid=trigger_test_id
        >
            {move || tr!("wishlist-add-button")}
        </button>
        <WishlistAddDialog
            open
            on_close=close_dialog
            title=tr!("wishlist-add-title")
            test_id="wishlist-add-song-dialog"
        >
            <section
                class="wishlist-existing-song-search"
                aria-label=move || tr!("wishlist-existing-song-heading")
                data-testid="wishlist-existing-song-search"
            >
                <h3>{move || tr!("wishlist-existing-song-heading")}</h3>
                <label class="field">
                    <span class="field-label">{move || tr!("wishlist-existing-song-search-label")}</span>
                    <input
                        class="input"
                        type="search"
                        autocomplete="off"
                        prop:value=move || existing_search.get()
                        on:input=move |event| existing_search.set(event_target_value(&event))
                        disabled=move || busy.get() || medley_pending.get()
                        data-testid="wishlist-add-existing-song-search"
                    />
                </label>
                <Show when=move || !matching_existing_songs.get().is_empty()>
                    <div class="wishlist-existing-song-results">
                        <For
                            each=move || matching_existing_songs.get()
                            key=|item| item.id
                            children=move |item| {
                                let item_id = item.id;
                                let title = item.title.clone();
                                let artist = item.artist.clone().unwrap_or_default();
                                let has_artist = !artist.is_empty();
                                view! {
                                    <button
                                        class="wishlist-existing-song-option"
                                        type="button"
                                        on:click=move |_| move_existing_song(item_id)
                                        disabled=move || busy.get() || medley_pending.get()
                                        data-testid=format!("wishlist-add-existing-song-{item_id}")
                                    >
                                        <span class="wishlist-existing-song-details">
                                            <strong>{title}</strong>
                                            <Show when=move || has_artist>
                                                <span class="muted">{artist.clone()}</span>
                                            </Show>
                                        </span>
                                        <span class="wishlist-existing-song-action">
                                            {move || tr!("wishlist-existing-song-action")}
                                        </span>
                                    </button>
                                }
                            }
                        />
                    </div>
                </Show>
                <Show when=move || !existing_search.get().trim().is_empty() && matching_existing_songs.get().is_empty()>
                    <p class="muted" role="status">{move || tr!("wishlist-song-search-empty")}</p>
                </Show>
            </section>
            <h3 class="wishlist-new-song-heading">{move || tr!("wishlist-new-song-heading")}</h3>
            <form class="wishlist-add-song-form" on:submit=on_create>
                <WishlistSongFields
                    title
                    artist
                    link
                    tempo
                    musical_key
                    pending=lookup_pending
                    disabled=pending
                    error
                />

                <Show when=move || matching_title.get().is_some()>
                    <p class="form-error" role="status" data-testid="wishlist-duplicate-warning">
                        {move || if matching_title.get() == Some(true) {
                            tr!("wishlist-duplicate-exact")
                        } else {
                            tr!("wishlist-duplicate-title")
                        }}
                    </p>
                </Show>

                <div class="form-actions">
                    <Show when=move || has_metadata_options.get()>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-haspopup="dialog"
                            aria-expanded=move || metadata_open.get().to_string()
                            on:click=move |_| metadata_open.set(true)
                            disabled=move || pending.get()
                            data-testid="wishlist-create-metadata-open"
                        >
                            {move || {
                                let title = tr!("wishlist-metadata-edit");
                                let count = selected_metadata_count.get();
                                if count == 0 {
                                    title
                                } else {
                                    format!("{title} ({count})")
                                }
                            }}
                        </button>
                    </Show>
                    <button
                        class="btn btn-primary"
                        type="submit"
                        data-testid="create-song"
                        disabled=move || busy.get() || matching_title.get() == Some(true)
                    >
                        {move || if pending.get() {
                            tr!("wishlist-saving")
                        } else {
                            tr!("wishlist-add-button")
                        }}
                    </button>
                </div>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert" data-testid="wishlist-create-error">
                    {move || error.get().unwrap_or_default()}
                </p>
            </Show>
            <Show when=move || metadata_open.get() && has_metadata_options.get()>
                <button
                    class="wishlist-metadata-backdrop"
                    type="button"
                    aria-label=move || tr!("wishlist-metadata-close")
                    on:click=move |_| metadata_open.set(false)
                    disabled=move || pending.get()
                    data-testid="wishlist-create-metadata-backdrop"
                ></button>
                <PopupModal data_testid="wishlist-create-metadata-popup">
                    <section
                        class="wishlist-metadata-dialog popup-modal-panel"
                        role="dialog"
                        aria-modal="true"
                        aria-labelledby="wishlist-create-metadata-title"
                        data-testid="wishlist-create-metadata-dialog"
                    >
                        <header class="wishlist-metadata-dialog-header">
                            <h2 id="wishlist-create-metadata-title">
                                {move || tr!("wishlist-metadata-edit")}
                            </h2>
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                aria-label=move || tr!("wishlist-metadata-close")
                                on:click=move |_| metadata_open.set(false)
                                disabled=move || pending.get()
                            >
                                "×"
                            </button>
                        </header>
                        <div class="wishlist-metadata-fields">
                            <SongLabelPicker
                                label_ids
                                disabled=Signal::derive(move || pending.get())
                            />
                        </div>
                        <div class="form-actions">
                            <button
                                class="btn btn-primary btn-sm"
                                type="button"
                                on:click=move |_| metadata_open.set(false)
                                disabled=move || pending.get()
                                data-testid="wishlist-create-metadata-done"
                            >
                                {move || tr!("wishlist-metadata-done")}
                            </button>
                        </div>
                    </section>
                </PopupModal>
            </Show>
        </WishlistAddDialog>
    }
    .into_any()
}

fn has_matching_title(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    items: RwSignal<Vec<WishlistItem>>,
) -> Option<bool> {
    let title = title.get().trim().to_lowercase();
    if title.is_empty() {
        return None;
    }
    let artist = artist.get().trim().to_lowercase();
    let items = items.get();
    if items.iter().any(|item| {
        item.title.trim().to_lowercase() == title
            && item
                .artist
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_lowercase()
                == artist
    }) {
        Some(true)
    } else if items
        .iter()
        .any(|item| item.title.trim().to_lowercase() == title)
    {
        Some(false)
    } else {
        None
    }
}
