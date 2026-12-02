use super::{
    add_dialog::WishlistAddDialog, api::wishlist_move_category, grouping::sort_wishlist_items,
    metadata::SongMetadataFields,
};
use crate::models::WISHLIST_MUSICAL_KEYS;
#[cfg(feature = "ssr")]
use crate::models::{WishlistCategory, WishlistSongDetails};
use crate::{
    components::layout::PopupModal,
    models::{Member, MemberRole, SongMetadataOptions, SongMetadataSelection, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[server(WishlistCreate, "/api")]
async fn wishlist_create(
    title: String,
    artist: String,
    link: String,
    tempo: String,
    musical_key: String,
) -> Result<WishlistItem, ServerFnError> {
    create_wishlist_item(title, artist, link, tempo, musical_key, None, Vec::new()).await
}

#[server(WishlistCreateWithMetadata, "/api")]
async fn wishlist_create_with_metadata(
    title: String,
    artist: String,
    link: String,
    tempo: String,
    musical_key: String,
    category_id: Option<uuid::Uuid>,
    label_ids: Option<Vec<uuid::Uuid>>,
) -> Result<WishlistItem, ServerFnError> {
    create_wishlist_item(
        title,
        artist,
        link,
        tempo,
        musical_key,
        category_id,
        label_ids.unwrap_or_default(),
    )
    .await
}

#[cfg(feature = "ssr")]
async fn create_wishlist_item(
    title: String,
    artist: String,
    link: String,
    tempo: String,
    musical_key: String,
    category_id: Option<uuid::Uuid>,
    label_ids: Vec<uuid::Uuid>,
) -> Result<WishlistItem, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let link_title = resolve_link_title(&link).await;
    let tempo = parse_wishlist_tempo(&tempo)?;
    WishlistItem::create_with_song_metadata(
        &pool,
        WishlistSongDetails {
            title: &title,
            artist: Some(&artist),
            link: Some(&link),
            link_title: link_title.as_deref(),
            tempo,
            musical_key: Some(&musical_key),
        },
        &[],
        WishlistCategory::Song,
        member.id,
        &member.name,
        category_id,
        &label_ids,
    )
    .await
    .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistDelete, "/api")]
async fn wishlist_delete(item_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    WishlistItem::delete(
        &pool,
        item_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(WishlistUpdate, "/api")]
async fn wishlist_update(
    item_id: uuid::Uuid,
    title: String,
    artist: String,
    link: String,
    tempo: String,
    musical_key: String,
    metadata: Option<SongMetadataSelection>,
) -> Result<WishlistItem, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    let link_title = resolve_link_title(&link).await;
    let tempo = parse_wishlist_tempo(&tempo)?;
    WishlistItem::update_details_with_song_metadata(
        &pool,
        item_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
        WishlistSongDetails {
            title: &title,
            artist: Some(&artist),
            link: Some(&link),
            link_title: link_title.as_deref(),
            tempo,
            musical_key: Some(&musical_key),
        },
        metadata.unwrap_or_default(),
    )
    .await
    .map_err(|error| ServerFnError::new(error.to_string()))
}
#[component]
pub fn WishlistSongFields(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    link: RwSignal<String>,
    tempo: RwSignal<String>,
    musical_key: RwSignal<String>,
    #[prop(optional, into)] disabled: Option<Signal<bool>>,
    #[prop(optional)] test_id_prefix: Option<&'static str>,
    #[prop(optional)] with_placeholders: bool,
) -> impl IntoView {
    let is_disabled = disabled.unwrap_or_else(|| Signal::derive(|| false));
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
    let key_options = WISHLIST_MUSICAL_KEYS
        .iter()
        .map(|key| view! { <option value=*key>{*key}</option> })
        .collect_view();

    view! {
        <div class="form-fields">
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-song-label")}</span>
                <input
                    class="input"
                    data-testid=title_test_id
                    type="text"
                    maxlength="120"
                    placeholder=move || {
                        if with_placeholders {
                            tr!("wishlist-song-placeholder")
                        } else {
                            String::new()
                        }
                    }
                    required
                    prop:value=move || title.get()
                    on:input=move |event| title.set(event_target_value(&event))
                    disabled=move || is_disabled.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-artist-label")}</span>
                <input
                    class="input"
                    data-testid=artist_test_id
                    type="text"
                    maxlength="120"
                    placeholder=move || {
                        if with_placeholders {
                            tr!("wishlist-artist-placeholder")
                        } else {
                            String::new()
                        }
                    }
                    prop:value=move || artist.get()
                    on:input=move |event| artist.set(event_target_value(&event))
                    disabled=move || is_disabled.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-link-label")}</span>
                <input
                    class="input"
                    data-testid=link_test_id
                    type="url"
                    maxlength="2048"
                    placeholder=move || {
                        if with_placeholders {
                            "https://".to_string()
                        } else {
                            String::new()
                        }
                    }
                    prop:value=move || link.get()
                    on:input=move |event| link.set(event_target_value(&event))
                    disabled=move || is_disabled.get()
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
                    disabled=move || is_disabled.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-key-label")}</span>
                <select
                    class="input"
                    data-testid=key_test_id
                    prop:value=move || musical_key.get()
                    on:change=move |event| musical_key.set(event_target_value(&event))
                    disabled=move || is_disabled.get()
                >
                    <option value="">{move || tr!("wishlist-key-unknown")}</option>
                    {key_options}
                </select>
            </label>
        </div>
    }
}

#[component]
pub fn EditSongForm(
    edit_pending: RwSignal<bool>,
    editing: RwSignal<bool>,
    confirm_delete: RwSignal<bool>,
    item: RwSignal<WishlistItem>,
    current_member: Member,
    on_updated: Callback<WishlistItem>,
    #[prop(optional)] page_mode: bool,
) -> impl IntoView {
    let can_delete = current_member.role == MemberRole::Admin
        || item.get().proposed_by_id == Some(current_member.id);

    let item_id = item.get().id;
    let title = RwSignal::new(item.get().title.clone());
    let artist = RwSignal::new(item.get().artist.clone().unwrap_or_default());
    let link = RwSignal::new(item.get().link.clone().unwrap_or_default());
    let tempo = RwSignal::new(item.get().tempo.map(|i| i.to_string()).unwrap_or_default());
    let musical_key = RwSignal::new(item.get().musical_key.clone().unwrap_or_default());
    let category_id = RwSignal::new(
        item.get()
            .song_category
            .as_ref()
            .map(|category| category.id),
    );
    let label_ids = RwSignal::new(item.get().labels.iter().map(|label| label.id).collect());

    let error = RwSignal::new(Option::<String>::None);

    let update_song = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        edit_pending.set(true);
        error.set(None);

        leptos::task::spawn_local(async move {
            match wishlist_update(
                item_id,
                title.get(),
                artist.get(),
                link.get(),
                tempo.get(),
                musical_key.get(),
                Some(SongMetadataSelection {
                    category_id: category_id.get(),
                    label_ids: label_ids.get(),
                }),
            )
            .await
            {
                Ok(mut updated) => {
                    let existing = item.get_untracked();
                    updated.medley_category = existing.medley_category;
                    updated.medley_labels = existing.medley_labels;
                    title.set(updated.title.clone());
                    artist.set(updated.artist.clone().unwrap_or_default());
                    link.set(updated.link.clone().unwrap_or_default());
                    tempo.set(updated.tempo.map(|i| i.to_string()).unwrap_or_default());
                    musical_key.set(updated.musical_key.clone().unwrap_or_default());
                    item.set(updated.clone());
                    on_updated.run(updated);
                    edit_pending.set(false);
                    editing.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            edit_pending.set(false);
        });
    };
    let cancel_edit = Callback::new(move |_: ()| {
        title.set(item.get().title.clone());
        artist.set(item.get().artist.clone().unwrap_or_default());
        link.set(item.get().link.clone().unwrap_or_default());
        tempo.set(item.get().tempo.map(|i| i.to_string()).unwrap_or_default());
        musical_key.set(item.get().musical_key.clone().unwrap_or_default());
        category_id.set(
            item.get()
                .song_category
                .as_ref()
                .map(|category| category.id),
        );
        label_ids.set(item.get().labels.iter().map(|label| label.id).collect());
        error.set(None);
        editing.set(false);
    });

    view! {
            <Show when=move || !page_mode>
                <button
                    class="wishlist-edit-backdrop"
                    type="button"
                    aria-label=move || tr!("wishlist-close-edit")
                    on:click=move |_| cancel_edit.run(())
                    disabled=move || edit_pending.get()
                ></button>
            </Show>
            <form
                class="wishlist-edit-form popup-modal-panel"
                class:wishlist-page-editor=page_mode
                role=if page_mode { "form" } else { "dialog" }
                aria-modal=move || (!page_mode).then_some("true")
                aria-label=move || tr!("wishlist-edit")
                data-testid="wishlist-song-edit-form"
                on:submit=update_song
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if event.key() == "Escape" && !edit_pending.get() {
                        cancel_edit.run(());
                    }
                }
            >
                <WishlistSongFields title artist link tempo musical_key/>
                <details class="wishlist-metadata-editor" data-testid="wishlist-metadata-details">
                    <summary>{move || tr!("wishlist-metadata-edit")}</summary>
                    <SongMetadataFields
                        label_ids
                        disabled=Signal::derive(move || edit_pending.get())
                    />
                </details>
                <div class="form-actions">
                    <button class="btn btn-primary btn-sm" type="submit" data-testid="wishlist-save-edit" disabled=move || edit_pending.get()>
                        {move || if edit_pending.get() { tr!("wishlist-edit-saving") } else { tr!("wishlist-save-edit") }}
                    </button>
                    <button class="btn btn-ghost btn-sm" type="button" data-testid="wishlist-cancel-edit" on:click=move |_| cancel_edit.run(()) disabled=move || edit_pending.get()>
                        {move || tr!("admin-cancel")}
                    </button>
                    {if can_delete {
                        view! {
                            <button
                                class="btn btn-ghost btn-danger btn-sm wishlist-delete-button"
                                type="button"
                                data-testid="wishlist-delete"
                                on:click=move |_| confirm_delete.set(true)
                                disabled=move || edit_pending.get()
                            >
                                {move || tr!("wishlist-delete")}
                            </button>
                        }
                        .into_any()
                    } else {
                        ().into_any()
                    }}
                </div>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert" data-testid="wishlist-edit-error">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        }.into_any()
}

#[component]
pub fn DeleteConfirmationForm(
    item_id: uuid::Uuid,
    item_name: String,
    confirm_delete: RwSignal<bool>,
    on_deleted: Callback<uuid::Uuid>,
) -> impl IntoView {
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);

    let delete_item = move |_| {
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_delete(item_id).await {
                Ok(()) => on_deleted.run(item_id),
                Err(message) => error.set(Some(message.to_string())),
            }
            confirm_delete.set(false);
            pending.set(false);
        });
    };

    view! {
        <div class="admin-delete-backdrop" data-testid="delete-confirmation-popup">
            <section
                class="admin-delete-dialog"
                role="dialog"
                aria-modal="true"
                aria-label=move || tr!("wishlist-delete-title")
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if event.key() == "Escape" && !pending.get() {
                        confirm_delete.set(false);
                    }
                }
            >
                <div class="admin-delete-dialog-content">
                    <h2>{move || tr!("wishlist-delete-title")}</h2>
                    <p>{move || tr!("wishlist-confirm-delete", {"name" => item_name.clone()})}</p>
                    <Show when=move || error.get().is_some()>
                        <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                    </Show>
                    <div class="admin-delete-dialog-actions">
                        <button
                            class="btn btn-ghost btn-danger btn-sm"
                            type="button"
                            data-testid="wishlist-confirm-delete"
                            on:click=delete_item
                            disabled=move || pending.get()
                        >
                            {move || if pending.get() {
                                tr!("wishlist-deleting")
                            } else {
                                tr!("wishlist-delete")
                            }}
                        </button>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            data-testid="wishlist-cancel-delete"
                            on:click=move |_| confirm_delete.set(false)
                            disabled=move || pending.get()
                        >
                            {move || tr!("admin-cancel")}
                        </button>
                    </div>
                </div>
            </section>
        </div>
    }
}

#[component]
pub fn CreateSong(
    items: RwSignal<Vec<WishlistItem>>,
    on_created: Callback<WishlistItem>,
    medley_pending: RwSignal<bool>,
    #[prop(optional)] category_id: uuid::Uuid,
    #[prop(optional)] trigger_test_id: Option<String>,
) -> impl IntoView {
    let title = RwSignal::new(String::new());
    let artist = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let tempo = RwSignal::new(String::new());
    let musical_key = RwSignal::new(String::new());
    let default_category_id = (!category_id.is_nil()).then_some(category_id);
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
        if pending.get() || medley_pending.get() {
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
        if matching_title.get() == Some(true) {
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
        if !pending.get() {
            metadata_open.set(false);
            open.set(false);
        }
    });
    let trigger_test_id = trigger_test_id.unwrap_or_else(|| "wishlist-add-song-open".to_string());

    view! {
        <button
            class="btn btn-primary btn-sm"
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
                        disabled=move || pending.get() || medley_pending.get()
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
                                        disabled=move || pending.get() || medley_pending.get()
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
                    with_placeholders=true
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
                        disabled=move || pending.get() || matching_title.get() == Some(true)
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
                        <SongMetadataFields
                            label_ids
                            disabled=Signal::derive(move || pending.get())
                        />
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

#[cfg(feature = "ssr")]
#[derive(serde::Deserialize)]
struct YoutubeOembed {
    title: String,
}

#[cfg(feature = "ssr")]
async fn resolve_link_title(link: &str) -> Option<String> {
    let url = reqwest::Url::parse(link).ok()?;
    if !matches!(
        url.host_str(),
        Some(
            "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
        )
    ) {
        return None;
    }

    let response = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
    {
        Ok(client) => {
            client
                .get("https://www.youtube.com/oembed")
                .query(&[("url", link), ("format", "json")])
                .send()
                .await
        }
        Err(error) => {
            tracing::warn!(%error, "Could not build YouTube metadata client");
            return None;
        }
    };

    match response {
        Ok(response) if response.status().is_success() => {
            match response.json::<YoutubeOembed>().await {
                Ok(metadata) if !metadata.title.trim().is_empty() => {
                    Some(metadata.title.trim().chars().take(200).collect())
                }
                Ok(_) => None,
                Err(error) => {
                    tracing::warn!(%error, "Could not decode YouTube link metadata");
                    None
                }
            }
        }
        Ok(response) => {
            tracing::warn!(status = %response.status(), "Could not fetch YouTube link metadata");
            None
        }
        Err(error) => {
            tracing::warn!(%error, "Could not fetch YouTube link metadata");
            None
        }
    }
}

#[cfg(feature = "ssr")]
fn parse_wishlist_tempo(value: &str) -> Result<Option<i32>, ServerFnError> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<i32>()
        .map(Some)
        .map_err(|_| ServerFnError::new("Tempo must be a whole number of BPM"))
}
