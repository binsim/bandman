use super::chrome::apply_saved_song;
use crate::{
    components::{
        dismissible::listen_dismiss,
        icons::{EditIconButton, LinkIcon},
        inline_edit::{EditableField, focus_first_field, focus_left_editor},
    },
    models::{WishlistItem, wishlist_musical_keys},
    pages::wishlist::{
        api::{wishlist_update_song_information, wishlist_update_song_title},
        song_lookup::{SongFeatureLookupButton, SongFeatureLookupSaveButton},
        song_suggest::{SuggestField, SuggestKind},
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
    #[prop(optional)] compact: bool,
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

    let has_details = Memo::new(move |_| {
        let current = item.get();
        current.link.is_some() || current.tempo.is_some() || current.musical_key.is_some()
    });
    let add_button = move || {
        view! {
            <EditIconButton
                label=Signal::derive(move || tr!("wishlist-song-information-add"))
                test_id="wishlist-song-information-add"
                on_click=Callback::new(move |_| {
                    fill_from_item();
                    adding.set(true);
                })
            />
        }
    };

    view! {
        <section
            class=if compact {
                "wishlist-medley-song-info"
            } else {
                "wishlist-issue-sidebar-section wishlist-song-information-panel"
            }
            data-testid=if compact {
                "wishlist-medley-song-info"
            } else {
                "wishlist-song-information-panel"
            }
            class:is-empty=move || compact && !has_details.get()
            class:is-editing=move || {
                compact
                    && (adding.get()
                        || editing_link.get()
                        || editing_tempo.get()
                        || editing_key.get())
            }
        >
            <Show when=move || !compact>
                <header>
                    <h2>{move || tr!("wishlist-song-information")}</h2>
                    <Show when=move || can_edit && missing_any.get() && !adding.get()>
                        {add_button()}
                    </Show>
                </header>
            </Show>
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
                    <label class="field">
                        <span class="field-label">{move || tr!("wishlist-link-label")}</span>
                        <input class="input" data-testid="wishlist-link" type="url" maxlength="2048" prop:value=move || link.get() on:input=move |event| link.set(event_target_value(&event)) disabled=move || pending.get()/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || tr!("wishlist-tempo-label")}</span>
                        <input class="input" data-testid="wishlist-tempo" type="number" min="20" max="300" prop:value=move || tempo.get() on:input=move |event| tempo.set(event_target_value(&event)) disabled=move || pending.get()/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || tr!("wishlist-key-label")}</span>
                        <select class="input" data-testid="wishlist-key" prop:value=move || musical_key.get() on:change=move |event| musical_key.set(event_target_value(&event)) disabled=move || pending.get()>
                            <option value="">{move || tr!("wishlist-key-unknown")}</option>
                            {wishlist_musical_keys().map(|key| { let value = key.clone(); view! { <option value=value>{key}</option> } }).collect_view()}
                        </select>
                    </label>
                    <SongFeatureLookupButton
                        title=Signal::derive(move || item.get().title)
                        artist=Signal::derive(move || item.get().artist.unwrap_or_default())
                        tempo
                        musical_key
                        disabled=pending.into()
                        pending
                        error
                        test_id="wishlist-song-lookup-features"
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
                                {wishlist_musical_keys().map(|key| { let value = key.clone(); view! { <option value=value>{key}</option> } }).collect_view()}
                            </select>
                        </EditableField>
                    </Show>
                    <Show when=move || !compact && can_edit && missing_features.get() && !adding.get()>
                        <SongFeatureLookupSaveButton
                            item
                            pending
                            error
                            on_updated=Callback::new(move |updated| {
                                apply_saved_song(item, updated);
                                on_updated.run(item.get_untracked());
                            })
                        />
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
pub(super) fn CompactSongDetails(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    link: RwSignal<String>,
    tempo: RwSignal<String>,
    musical_key: RwSignal<String>,
    disabled: Signal<bool>,
    lookup_pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    #[prop(default = "wishlist-link")] link_test_id: &'static str,
    #[prop(default = "wishlist-tempo")] tempo_test_id: &'static str,
    #[prop(default = "wishlist-key")] key_test_id: &'static str,
    #[prop(default = "wishlist-song-lookup-features")] lookup_test_id: &'static str,
) -> impl IntoView {
    view! {
        <div class="wishlist-song-information-add">
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-link-label")}</span>
                <input class="input" data-testid=link_test_id type="url" maxlength="2048" prop:value=move || link.get() on:input=move |event| link.set(event_target_value(&event)) disabled=move || disabled.get()/>
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-tempo-label")}</span>
                <input class="input" data-testid=tempo_test_id type="number" min="20" max="300" prop:value=move || tempo.get() on:input=move |event| tempo.set(event_target_value(&event)) disabled=move || disabled.get()/>
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-key-label")}</span>
                <select class="input" data-testid=key_test_id prop:value=move || musical_key.get() on:change=move |event| musical_key.set(event_target_value(&event)) disabled=move || disabled.get()>
                    <option value="">{move || tr!("wishlist-key-unknown")}</option>
                    {wishlist_musical_keys().map(|key| { let value = key.clone(); view! { <option value=value>{key}</option> } }).collect_view()}
                </select>
            </label>
            <SongFeatureLookupButton
                title=Signal::derive(move || title.get())
                artist=Signal::derive(move || artist.get())
                tempo
                musical_key
                disabled
                pending=lookup_pending
                error
                test_id=lookup_test_id
            />
        </div>
    }
}

#[component]
pub(super) fn SongTitleEditor(
    item: RwSignal<WishlistItem>,
    can_edit: bool,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
    #[prop(optional)] compact: bool,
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
        editing.set(false);
    };
    let save = Callback::new(move |_: ()| {
        if pending.get() || !editing.get() || title.get().trim().is_empty() {
            return;
        }
        let current = item.get_untracked();
        let title_changed = title.get() != current.title
            || artist.get() != current.artist.clone().unwrap_or_default();
        let info_changed = compact
            && (link.get() != current.link.clone().unwrap_or_default()
                || tempo.get()
                    != current
                        .tempo
                        .map(|value| value.to_string())
                        .unwrap_or_default()
                || musical_key.get() != current.musical_key.clone().unwrap_or_default());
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

    let edit_test_id = if compact {
        "wishlist-medley-song-edit"
    } else {
        "wishlist-detail-edit"
    };
    let form_test_id = if compact {
        "wishlist-medley-song-edit-form"
    } else {
        "wishlist-song-edit-form"
    };
    let artist_test_id = if compact {
        "wishlist-medley-song-artist"
    } else {
        "wishlist-detail-artist"
    };

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class=if compact {
                    "wishlist-medley-song-title"
                } else {
                    "wishlist-issue-title-row"
                }>
                    <div class=if compact { "wishlist-medley-song-title-text" } else { "wishlist-issue-title" }>
                        {if compact {
                            view! { <h3>{move || item.get().title}</h3> }.into_any()
                        } else {
                            view! { <h1>{move || item.get().title}</h1> }.into_any()
                        }}
                        <span class:wishlist-medley-song-title-meta=compact>
                            <Show when=move || item.get().artist.is_some()>
                                <span class:wishlist-artist=compact data-testid=artist_test_id>
                                    {move || item.get().artist}
                                </span>
                            </Show>
                            <Show when=move || compact && can_edit>
                                <EditIconButton
                                    label=Signal::derive(move || tr!("wishlist-edit-song-details"))
                                    test_id=edit_test_id
                                    on_click=Callback::new(move |_| {
                                        reset();
                                        editing.set(true);
                                    })
                                />
                            </Show>
                        </span>
                    </div>
                    <Show when=move || !compact && can_edit>
                        <EditIconButton
                            label=Signal::derive(move || tr!("wishlist-edit-song-details"))
                            test_id=edit_test_id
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
                class:wishlist-medley-song-title-edit=compact
                data-testid=form_test_id
                node_ref=form_ref
                on:submit=move |event| {
                    event.prevent_default();
                    save.run(());
                }
                on:focusout=move |event| {
                    if !pending.get() && !lookup_pending.get() && focus_left_editor(&event) {
                        set_timeout(
                            move || {
                                if !pending.get_untracked() && !lookup_pending.get_untracked() {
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
                    with_label=compact
                    required=true
                />
                <SuggestField
                    kind=SuggestKind::Artist
                    title
                    artist
                    disabled=pending.into()
                    test_id="wishlist-artist".to_string()
                    with_label=compact
                />
                <Show when=move || compact>
                    <CompactSongDetails
                        title
                        artist
                        link
                        tempo
                        musical_key
                        disabled=pending.into()
                        lookup_pending
                        error
                    />
                </Show>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </Show>
    }
}
