use super::{
    add_dialog::WishlistAddDialog,
    api::wishlist_create_with_metadata,
    cards::MedleyCardInner,
    listing::{pointer_drag_transform, start_pointer_drag},
    modify_song::WishlistSongFields,
};
use crate::models::WishlistItem;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[component]
pub(crate) fn WishlistSongPicker(
    candidates: Memo<Vec<WishlistItem>>,
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    disabled: Signal<bool>,
    #[prop(optional)] require_query: bool,
    #[prop(optional)] on_create_new: Option<Callback<String>>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let filtered_candidates = Memo::new(move |_| {
        let query = query.get().trim().to_lowercase();
        if require_query && query.is_empty() {
            return Vec::new();
        }
        candidates
            .get()
            .into_iter()
            .filter(|item| {
                query.is_empty()
                    || item.title.to_lowercase().contains(&query)
                    || item
                        .artist
                        .as_deref()
                        .is_some_and(|artist| artist.to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>()
    });

    view! {
        <section class="wishlist-song-picker" data-testid="wishlist-song-picker">
            <label class="field wishlist-song-picker-search">
                <span class="field-label">{move || tr!("wishlist-song-search")}</span>
                <input
                    class="input"
                    type="search"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |event| query.set(event_target_value(&event))
                    disabled=move || disabled.get()
                    data-testid="wishlist-song-search"
                />
            </label>
            <div class="wishlist-song-picker-options" role="group" aria-label=move || tr!("wishlist-medley-select-song")>
                <For
                    each=move || filtered_candidates.get()
                    key=|item| item.id
                    children=move |item| {
                        let item_id = item.id;
                        let title = item.title.clone();
                        let artist = item.artist.clone();
                        let show_artist = artist.clone();
                        let selected = Memo::new(move |_| selected_ids.get().contains(&item_id));
                        view! {
                            <label class="wishlist-song-picker-option">
                                <input
                                    type="checkbox"
                                    aria-label=move || tr!("wishlist-medley-select-song")
                                    prop:checked=move || selected.get()
                                    on:change=move |_| selected_ids.update(|ids| {
                                        if ids.contains(&item_id) {
                                            ids.retain(|id| *id != item_id);
                                        } else {
                                            ids.push(item_id);
                                        }
                                    })
                                    disabled=move || disabled.get()
                                    data-testid=format!("wishlist-song-picker-{item_id}")
                                />
                                <span>
                                    <strong>{title.clone()}</strong>
                                    <Show when=move || show_artist.is_some()>
                                        <span class="muted">{artist.clone()}</span>
                                    </Show>
                                </span>
                            </label>
                        }
                    }
                />
                <Show when=move || require_query && query.get().trim().is_empty()>
                    <p class="muted" role="status">{move || tr!("wishlist-medley-search-to-add")}</p>
                </Show>
                <Show when=move || {
                    (!require_query || !query.get().trim().is_empty())
                        && filtered_candidates.get().is_empty()
                }>
                    <p class="muted" role="status">{move || tr!("wishlist-song-search-empty")}</p>
                    <Show when=move || on_create_new.is_some()>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            disabled=move || disabled.get()
                            data-testid="medley-create-song-button"
                            on:click=move |_| {
                                if let Some(on_create_new) = on_create_new {
                                    on_create_new.run(query.get());
                                }
                            }
                        >
                            {move || tr!("wishlist-medley-create-song")}
                        </button>
                    </Show>
                </Show>
            </div>
        </section>
    }
}

#[component]
pub(super) fn WishlistMedleyControls(
    selecting_medley: RwSignal<bool>,
    new_medley_name: RwSignal<String>,
    selected_songs: RwSignal<Vec<uuid::Uuid>>,
    candidates: Memo<Vec<WishlistItem>>,
    medley_pending: RwSignal<bool>,
    medley_error: RwSignal<Option<String>>,
    on_create_medley: Callback<()>,
) -> AnyView {
    let close_dialog = Callback::new(move |_: ()| {
        if !medley_pending.get() {
            selecting_medley.set(false);
            selected_songs.set(Vec::new());
            new_medley_name.set(String::new());
            medley_error.set(None);
        }
    });
    view! {
        <WishlistAddDialog
            open=selecting_medley
            on_close=close_dialog
            title=tr!("wishlist-medley-start")
            test_id="wishlist-create-medley-dialog"
        >
            <div class="wishlist-medley-controls" data-testid="wishlist-medley-create-form">
                <div class="wishlist-medley-selection-actions">
                    <span class="muted">
                        {move || tr!("wishlist-medley-selected", {"count" => selected_songs.get().len().to_string()})}
                    </span>
                    <input
                        class="input wishlist-medley-name-input"
                        maxlength="120"
                        style="max-width:22rem"
                        aria-label=move || tr!("wishlist-medley-name")
                        placeholder=move || tr!("wishlist-medley-name")
                        prop:value=move || new_medley_name.get()
                        on:input=move |event| new_medley_name.set(event_target_value(&event))
                        disabled=move || medley_pending.get()
                        data-testid="medley-name-input"
                    />
                </div>
                <WishlistSongPicker
                    candidates
                    selected_ids=selected_songs
                    disabled=Signal::derive(move || medley_pending.get())
                />
                <Show when=move || selected_songs.get().len() < 2 >
                    <span class="form-error">
                        {move || tr!("wishlist-medley-create-hint")}
                    </span>
                </Show>
                <Show when=move || medley_error.get().is_some()>
                    <p class="form-error" role="alert">{move || medley_error.get().unwrap_or_default()}</p>
                </Show>
                <div class="wishlist-medley-selection-actions">
                    <button
                        class="btn btn-primary btn-sm"
                        type="button"
                        on:click=move |_| on_create_medley.run(())
                        disabled=move || medley_pending.get() || selected_songs.get().len() < 2 || new_medley_name.get().trim().is_empty()
                        data-testid="save-medley"
                    >
                        {move || if medley_pending.get() { tr!("wishlist-medley-saving") } else { tr!("wishlist-medley-create") }}
                    </button>
                    <button
                        class="btn btn-ghost btn-sm"
                        type="button"
                        on:click=move |_| {
                            selecting_medley.set(false);
                            selected_songs.set(Vec::new());
                            new_medley_name.set(String::new());
                            medley_error.set(None);
                        }
                        disabled=move || medley_pending.get()
                        data-testid="cancel-medley"
                    >
                        {move || tr!("admin-cancel")}
                    </button>
                </div>
            </div>
        </WishlistAddDialog>
    }
    .into_any()
}

#[component]
pub(super) fn WishlistMedley(
    id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    selecting_medley: RwSignal<bool>,
) -> AnyView {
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
            class:is-pointer-draggable=move || {
                !selecting_medley.get()
                    && representative_song_id.get().is_some()
            }
            class:is-pointer-dragging=move || {
                pointer_drag
                    .get()
                    .is_some_and(|drag| {
                        representative_song_id.get() == Some(drag.payload.item_id) && drag.dragging
                    })
            }
            style:transform=move || drag_transform.get()
            on:pointerdown=move |event: leptos::ev::PointerEvent| {
                if selecting_medley.get_untracked() {
                    return;
                }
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
                <span class="wishlist-badge wishlist-status-badge" data-testid="wishlist-status-in-progress">
                    {move || tr!("wishlist-issue-in-progress")}
                </span>
            </Show>
            <Show when=move || {
                songs
                    .get()
                    .first()
                    .is_some_and(|song| song.status == crate::models::WishlistStatus::Ready)
            }>
                <span class="wishlist-badge wishlist-status-badge is-ready" data-testid="wishlist-status-ready">
                    {move || tr!("wishlist-issue-ready")}
                </span>
            </Show>
        </section>
    }
    .into_any()
}

#[component]
pub(crate) fn MedleyNewSongForm(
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
    let error = RwSignal::new(Option::<String>::None);
    let create_pending = RwSignal::new(false);
    let create = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if pending.get() || create_pending.get() || title.get().trim().is_empty() {
            return;
        }
        create_pending.set(true);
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
            create_pending.set(false);
            pending.set(false);
        });
    };

    view! {
        <form
            class="wishlist-medley-new-song"
            data-testid="medley-new-song-form"
            on:submit=create
        >
            <h3>{move || tr!("wishlist-medley-create-song")}</h3>
            <WishlistSongFields
                title
                artist
                link
                tempo
                musical_key
                disabled=Signal::derive(move || pending.get() || create_pending.get())
                test_id_prefix="medley-new-song"
            />
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <div class="form-actions">
                <button
                    class="btn btn-primary btn-sm"
                    type="submit"
                    disabled=move || pending.get() || create_pending.get() || title.get().trim().is_empty()
                    data-testid="medley-new-song-save"
                >
                    {move || tr!("wishlist-medley-create-song")}
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    disabled=move || create_pending.get()
                    data-testid="medley-new-song-cancel"
                    on:click=move |_| on_cancel.run(())
                >
                    {move || tr!("admin-cancel")}
                </button>
            </div>
        </form>
    }
}

pub(crate) fn medley_error_message(message: impl ToString) -> String {
    let message = message.to_string();
    if message.contains("A medley with this name already exists") {
        tr!("wishlist-duplicate-medley")
    } else {
        message
    }
}

pub(crate) fn medley_name_taken(
    items: &[WishlistItem],
    name: &str,
    except_id: Option<uuid::Uuid>,
) -> bool {
    let name = name.trim();
    items.iter().any(|item| {
        item.medley_id != except_id
            && item
                .medley_name
                .as_deref()
                .is_some_and(|existing| existing.trim().eq_ignore_ascii_case(name))
    })
}
