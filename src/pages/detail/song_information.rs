use super::chrome::apply_saved_song;
use crate::{
    components::{
        dismissible::listen_dismiss,
        icons::{EditIconButton, LinkIcon},
        inline_edit::{EditableField, focus_first_field, focus_left_editor},
    },
    models::WishlistItem,
    pages::wishlist::{
        api::{wishlist_update_song_information, wishlist_update_song_title},
        song_fields::{SongDetailFields, musical_key_options},
        song_lookup::{
            apply_lookup_to_fields, lookup_error_text, lookup_query_ready,
            wishlist_lookup_song_features,
        },
        song_suggest::{SuggestField, SuggestKind, resume_after_lookup},
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn SongInformationPanel(
    item: RwSignal<WishlistItem>,
    can_edit: bool,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let adding = RwSignal::new(false);
    let editing_link = RwSignal::new(false);
    let editing_tempo = RwSignal::new(false);
    let editing_key = RwSignal::new(false);
    let link = RwSignal::new(String::new());
    let tempo = RwSignal::new(String::new());
    let musical_key = RwSignal::new(String::new());
    let error = RwSignal::new(Option::<String>::None);
    let can_edit_signal = Signal::derive(move || can_edit);
    let pending_signal = Signal::derive(move || pending.get());

    let fill_from_item = move || {
        let current = item.get_untracked();
        link.set(current.link.unwrap_or_default());
        tempo.set(
            current
                .tempo
                .map(|value| value.to_string())
                .unwrap_or_default(),
        );
        musical_key.set(current.musical_key.unwrap_or_default());
        error.set(None);
    };
    let close_editors = move || {
        adding.set(false);
        editing_link.set(false);
        editing_tempo.set(false);
        editing_key.set(false);
        fill_from_item();
    };
    let save_fields = Callback::new(move |_: ()| {
        if pending.get()
            || !(adding.get() || editing_link.get() || editing_tempo.get() || editing_key.get())
        {
            return;
        }
        pending.set(true);
        error.set(None);
        let current = item.get_untracked();
        leptos::task::spawn_local(async move {
            match wishlist_update_song_information(
                current.id,
                link.get(),
                tempo.get(),
                musical_key.get(),
            )
            .await
            {
                Ok(updated) => {
                    apply_saved_song(item, updated);
                    on_updated.run(item.get_untracked());
                    close_editors();
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });
    let cancel = Callback::new(move |_: ()| close_editors());
    let missing_any = Memo::new(move |_| {
        let current = item.get();
        current.link.is_none() || current.tempo.is_none() || current.musical_key.is_none()
    });
    let missing_features = Memo::new(move |_| {
        let current = item.get();
        current.tempo.is_none() || current.musical_key.is_none()
    });
    let start_edit = Callback::new(move |_: ()| fill_from_item());
    let add_editor_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if adding.get()
            && let Some(editor) = add_editor_ref.get()
        {
            focus_first_field(&editor);
        }
    });
    listen_dismiss(
        adding.into(),
        add_editor_ref,
        save_fields,
        cancel,
        None,
        pending.into(),
    );

    let lookup_missing = Callback::new(move |_: ()| {
        if pending.get() {
            return;
        }
        let current = item.get_untracked();
        if !lookup_query_ready(
            &current.title,
            current.artist.as_deref().unwrap_or_default(),
        ) {
            return;
        }
        fill_from_item();
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_lookup_song_features(
                current.title.clone(),
                current.artist.clone().unwrap_or_default(),
            )
            .await
            {
                Ok(lookup) => {
                    let latest = item.get_untracked();
                    if latest.title == current.title && latest.artist == current.artist {
                        apply_lookup_to_fields(tempo, musical_key, &lookup);
                        match wishlist_update_song_information(
                            current.id,
                            link.get(),
                            tempo.get(),
                            musical_key.get(),
                        )
                        .await
                        {
                            Ok(updated) => {
                                apply_saved_song(item, updated);
                                on_updated.run(item.get_untracked());
                            }
                            Err(message) => error.set(Some(message.to_string())),
                        }
                    }
                }
                Err(message) => {
                    let latest = item.get_untracked();
                    if latest.title == current.title && latest.artist == current.artist {
                        error.set(Some(lookup_error_text(&message)));
                    }
                }
            }
            pending.set(false);
        });
    });

    view! {
        <section
            class="wishlist-issue-sidebar-section wishlist-song-information-panel"
            data-testid="wishlist-song-information-panel"
        >
            <header>
                <h2>{move || tr!("wishlist-song-information")}</h2>
                <Show when=move || can_edit && missing_any.get() && !adding.get()>
                    <EditIconButton
                        label=Signal::derive(move || tr!("wishlist-song-information-add"))
                        test_id="wishlist-song-information-add"
                        on_click=Callback::new(move |_| {
                            fill_from_item();
                            adding.set(true);
                        })
                    />
                </Show>
            </header>
            <Show when=move || adding.get()>
                <div
                    class="wishlist-song-information-add"
                    data-testid="wishlist-song-information-editor"
                    node_ref=add_editor_ref
                    on:focusout=move |event| {
                        if !pending.get() && focus_left_editor(&event) {
                            set_timeout(
                                move || {
                                    if !pending.get_untracked() {
                                        save_fields.run(());
                                    }
                                },
                                std::time::Duration::ZERO,
                            );
                        }
                    }
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" && !pending.get() {
                            close_editors();
                        } else if event.key() == "Enter" && !pending.get() {
                            event.prevent_default();
                            save_fields.run(());
                        }
                    }
                >
                    <SongDetailFields
                        title=Signal::derive(move || item.get().title)
                        artist=Signal::derive(move || item.get().artist.unwrap_or_default())
                        link
                        tempo
                        musical_key
                        disabled=pending.into()
                        pending
                        error
                        lookup_test_id="wishlist-song-lookup-features"
                    />
                </div>
            </Show>
            <Show when=move || !adding.get()>
                <div class="wishlist-song-information-details">
                    <Show when=move || item.get().link.is_some()>
                        <EditableField
                            editing=editing_link
                            pending=pending_signal
                            can_edit=can_edit_signal
                            on_save=save_fields
                            on_cancel=cancel
                            on_start=start_edit
                            view=ViewFn::from(move || {
                                let href = item.get().link;
                                view! {
                                    <a
                                        class="wishlist-badge wishlist-music-detail wishlist-song-link"
                                        data-testid="wishlist-song-link"
                                        href=href
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        on:click=move |event| event.stop_propagation()
                                    >
                                        <LinkIcon />
                                        {move || item.get().link_title.clone().unwrap_or_else(|| tr!("wishlist-open-link").to_string())}
                                    </a>
                                }.into_any()
                            })
                        >
                            <input
                                class="input"
                                data-testid="wishlist-link"
                                type="url"
                                maxlength="2048"
                                prop:value=move || link.get()
                                on:input=move |event| link.set(event_target_value(&event))
                                disabled=move || pending.get()
                            />
                        </EditableField>
                    </Show>
                    <Show when=move || item.get().tempo.is_some()>
                        <EditableField
                            editing=editing_tempo
                            pending=pending_signal
                            can_edit=can_edit_signal
                            on_save=save_fields
                            on_cancel=cancel
                            on_start=start_edit
                            view=ViewFn::from(move || view! {
                                <span class="wishlist-badge wishlist-music-detail" data-testid="wishlist-song-tempo">
                                    {move || tr!("wishlist-tempo-badge", {"tempo" => item.get().tempo.unwrap_or_default().to_string()})}
                                </span>
                            }.into_any())
                        >
                            <input
                                class="input"
                                data-testid="wishlist-tempo"
                                type="number"
                                min="20"
                                max="300"
                                prop:value=move || tempo.get()
                                on:input=move |event| tempo.set(event_target_value(&event))
                                disabled=move || pending.get()
                            />
                        </EditableField>
                    </Show>
                    <Show when=move || item.get().musical_key.is_some()>
                        <EditableField
                            editing=editing_key
                            pending=pending_signal
                            can_edit=can_edit_signal
                            on_save=save_fields
                            on_cancel=cancel
                            on_start=start_edit
                            view=ViewFn::from(move || view! {
                                <span class="wishlist-badge wishlist-music-detail" data-testid="wishlist-song-key">{move || item.get().musical_key}</span>
                            }.into_any())
                        >
                            <select
                                class="input"
                                data-testid="wishlist-key"
                                prop:value=move || musical_key.get()
                                on:change=move |event| {
                                    musical_key.set(event_target_value(&event));
                                    save_fields.run(());
                                }
                                disabled=move || pending.get()
                            >
                                <option value="">{move || tr!("wishlist-key-unknown")}</option>
                                {musical_key_options()}
                            </select>
                        </EditableField>
                    </Show>
                    <Show when=move || can_edit && missing_features.get() && !adding.get()>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            data-testid="wishlist-song-lookup-features"
                            disabled=move || {
                                pending.get()
                                    || !lookup_query_ready(
                                        &item.get().title,
                                        item.get().artist.as_deref().unwrap_or_default(),
                                    )
                            }
                            on:click=move |_| lookup_missing.run(())
                        >
                            {move || {
                                if pending.get() {
                                    tr!("wishlist-lookup-pending")
                                } else {
                                    tr!("wishlist-lookup-features")
                                }
                            }}
                        </button>
                    </Show>
                </div>
            </Show>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

#[component]
pub(super) fn MedleySongInfo(item: RwSignal<WishlistItem>) -> impl IntoView {
    let has_details = Memo::new(move |_| {
        let current = item.get();
        current.link.is_some() || current.tempo.is_some() || current.musical_key.is_some()
    });
    view! {
        <section
            class="wishlist-medley-song-info"
            data-testid="wishlist-medley-song-info"
            class:is-empty=move || !has_details.get()
        >
            <div class="wishlist-song-information-details">
                <Show when=move || item.get().link.is_some()>
                    <a
                        class="wishlist-badge wishlist-music-detail wishlist-song-link"
                        data-testid="wishlist-song-link"
                        href=move || item.get().link
                        target="_blank"
                        rel="noopener noreferrer"
                        on:click=move |event| event.stop_propagation()
                    >
                        <LinkIcon />
                        {move || item.get().link_title.clone().unwrap_or_else(|| tr!("wishlist-open-link").to_string())}
                    </a>
                </Show>
                <Show when=move || item.get().tempo.is_some()>
                    <span class="wishlist-badge wishlist-music-detail" data-testid="wishlist-song-tempo">
                        {move || tr!("wishlist-tempo-badge", {"tempo" => item.get().tempo.unwrap_or_default().to_string()})}
                    </span>
                </Show>
                <Show when=move || item.get().musical_key.is_some()>
                    <span class="wishlist-badge wishlist-music-detail" data-testid="wishlist-song-key">{move || item.get().musical_key}</span>
                </Show>
            </div>
        </section>
    }
}

#[component]
pub(super) fn SongTitleEditor(
    item: RwSignal<WishlistItem>,
    can_edit: bool,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let title = RwSignal::new(item.get_untracked().title.clone());
    let artist = RwSignal::new(item.get_untracked().artist.clone().unwrap_or_default());
    let error = RwSignal::new(Option::<String>::None);
    let form_ref = NodeRef::<leptos::html::Form>::new();

    let reset = move || {
        let current = item.get_untracked();
        title.set(current.title);
        artist.set(current.artist.unwrap_or_default());
        error.set(None);
        editing.set(false);
    };
    let save = Callback::new(move |_: ()| {
        if pending.get() || !editing.get() || title.get().trim().is_empty() {
            return;
        }
        let current = item.get_untracked();
        if title.get() == current.title
            && artist.get() == current.artist.clone().unwrap_or_default()
        {
            editing.set(false);
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_update_song_title(current.id, title.get(), artist.get()).await {
                Ok(updated) => {
                    apply_saved_song(item, updated);
                    on_updated.run(item.get_untracked());
                    editing.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });
    Effect::new(move |_| {
        if editing.get()
            && let Some(form) = form_ref.get()
        {
            focus_first_field(&form);
        }
    });
    listen_dismiss(
        editing.into(),
        form_ref,
        save,
        Callback::new(move |_| reset()),
        None,
        pending.into(),
    );

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class="wishlist-issue-title-row">
                    <div class="wishlist-issue-title">
                        <h1>{move || item.get().title}</h1>
                        <Show when=move || item.get().artist.is_some()>
                            <span data-testid="wishlist-detail-artist">{move || item.get().artist}</span>
                        </Show>
                    </div>
                    <Show when=move || can_edit>
                        <EditIconButton
                            label=Signal::derive(move || tr!("wishlist-edit-song-details"))
                            test_id="wishlist-detail-edit"
                            on_click=Callback::new(move |_| {
                                reset();
                                editing.set(true);
                            })
                        />
                    </Show>
                </div>
            }
        >
            <form
                class="wishlist-title-edit"
                data-testid="wishlist-song-edit-form"
                node_ref=form_ref
                on:submit=move |event| {
                    event.prevent_default();
                    save.run(());
                }
                on:focusout=move |event| {
                    if !pending.get() && focus_left_editor(&event) {
                        set_timeout(
                            move || {
                                if !pending.get_untracked() {
                                    save.run(());
                                }
                            },
                            std::time::Duration::ZERO,
                        );
                    }
                }
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if event.key() == "Escape" && !pending.get() {
                        event.prevent_default();
                        reset();
                    } else if event.key() == "Enter" && !pending.get() {
                        event.prevent_default();
                        save.run(());
                    }
                }
            >
                <SuggestField
                    kind=SuggestKind::Title
                    title
                    artist
                    disabled=pending.into()
                    test_id="add-song-name".to_string()
                    required=true
                />
                <SuggestField
                    kind=SuggestKind::Artist
                    title
                    artist
                    disabled=pending.into()
                    test_id="wishlist-artist".to_string()
                />
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </Show>
    }
}

#[component]
pub(super) fn MedleySongEditor(
    item: RwSignal<WishlistItem>,
    can_edit: bool,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let title = RwSignal::new(item.get_untracked().title.clone());
    let artist = RwSignal::new(item.get_untracked().artist.clone().unwrap_or_default());
    let link = RwSignal::new(item.get_untracked().link.clone().unwrap_or_default());
    let tempo = RwSignal::new(
        item.get_untracked()
            .tempo
            .map(|value| value.to_string())
            .unwrap_or_default(),
    );
    let musical_key = RwSignal::new(item.get_untracked().musical_key.clone().unwrap_or_default());
    let error = RwSignal::new(Option::<String>::None);
    let lookup_pending = RwSignal::new(false);
    let save_after_lookup = RwSignal::new(false);
    let form_ref = NodeRef::<leptos::html::Form>::new();

    let reset = move || {
        let current = item.get_untracked();
        title.set(current.title);
        artist.set(current.artist.unwrap_or_default());
        link.set(current.link.unwrap_or_default());
        tempo.set(
            current
                .tempo
                .map(|value| value.to_string())
                .unwrap_or_default(),
        );
        musical_key.set(current.musical_key.unwrap_or_default());
        error.set(None);
        lookup_pending.set(false);
        save_after_lookup.set(false);
        editing.set(false);
    };
    let save = Callback::new(move |_: ()| {
        if pending.get() || !editing.get() || title.get().trim().is_empty() {
            return;
        }
        if lookup_pending.get()
            && (tempo.get().trim().is_empty() || musical_key.get().trim().is_empty())
        {
            save_after_lookup.set(true);
            return;
        }
        let current = item.get_untracked();
        let title_changed = title.get() != current.title
            || artist.get() != current.artist.clone().unwrap_or_default();
        let info_changed = link.get() != current.link.clone().unwrap_or_default()
            || tempo.get()
                != current
                    .tempo
                    .map(|value| value.to_string())
                    .unwrap_or_default()
            || musical_key.get() != current.musical_key.clone().unwrap_or_default();
        if !title_changed && !info_changed {
            editing.set(false);
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            if title_changed {
                match wishlist_update_song_title(current.id, title.get(), artist.get()).await {
                    Ok(updated) => {
                        apply_saved_song(item, updated);
                        on_updated.run(item.get_untracked());
                    }
                    Err(message) => {
                        error.set(Some(message.to_string()));
                        pending.set(false);
                        return;
                    }
                }
            }
            if info_changed {
                match wishlist_update_song_information(
                    current.id,
                    link.get(),
                    tempo.get(),
                    musical_key.get(),
                )
                .await
                {
                    Ok(updated) => {
                        apply_saved_song(item, updated);
                        on_updated.run(item.get_untracked());
                    }
                    Err(message) => {
                        error.set(Some(message.to_string()));
                        pending.set(false);
                        return;
                    }
                }
            }
            editing.set(false);
            pending.set(false);
        });
    });
    resume_after_lookup(lookup_pending, save_after_lookup, save);
    Effect::new(move |_| {
        if editing.get()
            && let Some(form) = form_ref.get()
        {
            focus_first_field(&form);
        }
    });
    listen_dismiss(
        editing.into(),
        form_ref,
        save,
        Callback::new(move |_| reset()),
        None,
        pending.into(),
    );

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class="wishlist-medley-song-title">
                    <div class="wishlist-medley-song-title-text">
                        <h3>{move || item.get().title}</h3>
                        <span class="wishlist-medley-song-title-meta">
                            <Show when=move || item.get().artist.is_some()>
                                <span class="wishlist-artist" data-testid="wishlist-medley-song-artist">
                                    {move || item.get().artist}
                                </span>
                            </Show>
                            <Show when=move || can_edit>
                                <EditIconButton
                                    label=Signal::derive(move || tr!("wishlist-edit-song-details"))
                                    test_id="wishlist-medley-song-edit"
                                    on_click=Callback::new(move |_| {
                                        reset();
                                        editing.set(true);
                                    })
                                />
                            </Show>
                        </span>
                    </div>
                </div>
            }
        >
            <form
                class="wishlist-title-edit wishlist-medley-song-title-edit"
                data-testid="wishlist-medley-song-edit-form"
                node_ref=form_ref
                on:submit=move |event| {
                    event.prevent_default();
                    save.run(());
                }
                on:focusout=move |event| {
                    if !pending.get() && focus_left_editor(&event) {
                        set_timeout(
                            move || {
                                if !pending.get_untracked() {
                                    save.run(());
                                }
                            },
                            std::time::Duration::ZERO,
                        );
                    }
                }
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if event.key() == "Escape" && !pending.get() {
                        event.prevent_default();
                        reset();
                    } else if event.key() == "Enter" && !pending.get() {
                        event.prevent_default();
                        save.run(());
                    }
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
                    test_id="add-song-name".to_string()
                    with_label=true
                    required=true
                    keep_details=true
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
                    test_id="wishlist-artist".to_string()
                    with_label=true
                    keep_details=true
                />
                <div class="wishlist-song-information-add">
                    <SongDetailFields
                        title
                        artist
                        link
                        tempo
                        musical_key
                        disabled=pending.into()
                        pending=lookup_pending
                        error
                        lookup_test_id="wishlist-song-lookup-features"
                    />
                </div>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </Show>
    }
}
