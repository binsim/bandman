#[cfg(feature = "ssr")]
use super::reccobeats::{run_suggest_search, suggest_artists, suggest_tracks};
use super::song_lookup::{
    SongFeatureLookup, apply_lookup_to_fields, lookup_error_text, lookup_query_ready,
    suggest_query_ready, wishlist_lookup_song_features, wishlist_lookup_track_features,
};
use leptos::prelude::*;
use leptos_fluent::tr;
use serde::{Deserialize, Serialize};

const SUGGEST_DELAY_MS: u64 = 150;

pub(crate) fn resume_after_lookup(
    lookup_pending: RwSignal<bool>,
    queued: RwSignal<bool>,
    action: Callback<()>,
) {
    Effect::new(move |_| {
        if queued.get() && !lookup_pending.get() {
            queued.set(false);
            action.run(());
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SuggestKind {
    Title,
    Artist,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Suggestion {
    Track {
        id: String,
        title: String,
        artist: String,
    },
    Artist(String),
}

#[server(WishlistSuggest, "/api")]
async fn wishlist_suggest(
    kind: SuggestKind,
    title: String,
    artist: String,
) -> Result<Vec<Suggestion>, ServerFnError> {
    let member = crate::auth::session::require_member().await?;
    let query = if kind == SuggestKind::Title {
        &title
    } else {
        &artist
    };
    if !suggest_query_ready(query) {
        return Ok(Vec::new());
    }
    let title = title.trim();
    let artist = artist.trim();
    if kind == SuggestKind::Title {
        let tracks = run_suggest_search(member.id, suggest_tracks(title, artist))
            .await
            .map_err(ServerFnError::new)?;
        Ok(tracks
            .into_iter()
            .filter_map(|track| {
                let artist = track.artists.into_iter().next()?.name;
                (!artist.is_empty()).then_some(Suggestion::Track {
                    id: track.id,
                    title: track.track_title,
                    artist,
                })
            })
            .collect())
    } else {
        let names = run_suggest_search(member.id, suggest_artists(artist, title))
            .await
            .map_err(ServerFnError::new)?;
        Ok(names.into_iter().map(Suggestion::Artist).collect())
    }
}

#[derive(Clone, Copy)]
struct SuggestJob {
    timeout: StoredValue<Option<TimeoutHandle>, LocalStorage>,
    abort: StoredValue<Option<ActionAbortHandle>, LocalStorage>,
}

impl SuggestJob {
    fn new() -> Self {
        Self {
            timeout: StoredValue::new_local(None),
            abort: StoredValue::new_local(None),
        }
    }

    fn cancel(self) {
        self.timeout.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.clear();
            }
        });
        self.abort.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.abort();
            }
        });
    }

    fn schedule(self, run: impl FnOnce() + 'static) {
        self.cancel();
        if let Ok(handle) =
            set_timeout_with_handle(run, std::time::Duration::from_millis(SUGGEST_DELAY_MS))
        {
            self.timeout.set_value(Some(handle));
        }
    }
}

fn fill_tempo_and_key(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    tempo: Option<RwSignal<String>>,
    musical_key: Option<RwSignal<String>>,
    pending: Option<RwSignal<bool>>,
    error: Option<RwSignal<Option<String>>>,
    lookup: impl std::future::Future<Output = Result<SongFeatureLookup, ServerFnError>> + 'static,
) {
    let (Some(tempo), Some(musical_key)) = (tempo, musical_key) else {
        return;
    };
    if pending.is_some_and(|pending| pending.get_untracked()) {
        return;
    }
    let expected_title = title.get_untracked();
    let expected_artist = artist.get_untracked();
    if !tempo.get_untracked().trim().is_empty() && !musical_key.get_untracked().trim().is_empty() {
        return;
    }
    if let Some(error) = error {
        error.set(None);
    }
    if let Some(pending) = pending {
        pending.set(true);
    }
    leptos::task::spawn_local(async move {
        let result = lookup.await;
        let (Some(current_title), Some(current_artist)) =
            (title.try_get_untracked(), artist.try_get_untracked())
        else {
            return;
        };
        if tempo.try_get_untracked().is_none() || musical_key.try_get_untracked().is_none() {
            return;
        }
        let same_query = current_title == expected_title && current_artist == expected_artist;
        if same_query {
            match result {
                Ok(result) => apply_lookup_to_fields(tempo, musical_key, &result),
                Err(message) => {
                    if let Some(error) = error {
                        let _ = error.try_set(Some(lookup_error_text(&message)));
                    }
                }
            }
        }
        if let Some(pending) = pending {
            let _ = pending.try_set(false);
        }
        if !same_query {
            lookup_missing_features(
                title,
                artist,
                Some(tempo),
                Some(musical_key),
                pending,
                error,
            );
        }
    });
}

fn lookup_missing_features(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    tempo: Option<RwSignal<String>>,
    musical_key: Option<RwSignal<String>>,
    pending: Option<RwSignal<bool>>,
    error: Option<RwSignal<Option<String>>>,
) {
    let (Some(title_value), Some(artist_value)) =
        (title.try_get_untracked(), artist.try_get_untracked())
    else {
        return;
    };
    if !lookup_query_ready(&title_value, &artist_value) {
        return;
    }
    fill_tempo_and_key(
        title,
        artist,
        tempo,
        musical_key,
        pending,
        error,
        wishlist_lookup_song_features(title.get_untracked(), artist.get_untracked()),
    );
}

#[component]
pub(crate) fn SuggestField(
    kind: SuggestKind,
    title: RwSignal<String>,
    artist: RwSignal<String>,
    disabled: Signal<bool>,
    test_id: String,
    #[prop(optional)] tempo: Option<RwSignal<String>>,
    #[prop(optional)] musical_key: Option<RwSignal<String>>,
    #[prop(optional)] pending: Option<RwSignal<bool>>,
    #[prop(optional)] error: Option<RwSignal<Option<String>>>,
    #[prop(optional)] with_label: bool,
    #[prop(optional)] with_placeholders: bool,
    #[prop(optional)] required: bool,
) -> impl IntoView {
    let title_field = kind == SuggestKind::Title;
    let value = if title_field { title } else { artist };
    let suggestions = RwSignal::new(Vec::<Suggestion>::new());
    let open = RwSignal::new(false);
    let focused = RwSignal::new(false);
    let searching = RwSignal::new(false);
    let job = SuggestJob::new();
    let search = Action::new_local(move |_: &()| async move {
        wishlist_suggest(kind, title.get_untracked(), artist.get_untracked()).await
    });

    Effect::new(move |_| {
        if search.version().get() == 0 {
            return;
        }
        match search.value().get() {
            Some(Ok(found)) => {
                let has_items = !found.is_empty();
                if title_field
                    && lookup_query_ready(&title.get_untracked(), &artist.get_untracked())
                {
                    let current_title = title.get_untracked();
                    let current_artist = artist.get_untracked();
                    if let Some(Suggestion::Track { id, .. }) = found.iter().find(|item| match item
                    {
                        Suggestion::Track {
                            title: found_title,
                            artist: found_artist,
                            ..
                        } => {
                            found_title
                                .trim()
                                .eq_ignore_ascii_case(current_title.trim())
                                && found_artist
                                    .trim()
                                    .eq_ignore_ascii_case(current_artist.trim())
                        }
                        Suggestion::Artist(_) => false,
                    }) {
                        fill_tempo_and_key(
                            title,
                            artist,
                            tempo,
                            musical_key,
                            pending,
                            None,
                            wishlist_lookup_track_features(id.clone()),
                        );
                    }
                }
                suggestions.set(found);
                open.set(has_items && focused.get_untracked());
                searching.set(false);
            }
            Some(Err(_)) => {
                suggestions.set(Vec::new());
                open.set(false);
                searching.set(false);
                if let Some(error) = error {
                    error.set(Some(tr!("wishlist-lookup-failed").to_string()));
                }
            }
            None => {}
        }
    });

    let refresh = move || {
        if disabled.get_untracked() || !suggest_query_ready(&value.get_untracked()) {
            suggestions.set(Vec::new());
            open.set(false);
            searching.set(false);
            return;
        }
        searching.set(true);
        job.abort.set_value(Some(search.dispatch(())));
    };

    let hide = move || {
        suggestions.set(Vec::new());
        open.set(false);
        searching.set(false);
        job.cancel();
    };

    let label = move || {
        if title_field {
            tr!("wishlist-song-label").to_string()
        } else {
            tr!("wishlist-artist-label").to_string()
        }
    };
    let placeholder = move || {
        if !with_placeholders {
            String::new()
        } else if title_field {
            tr!("wishlist-song-placeholder").to_string()
        } else {
            tr!("wishlist-artist-placeholder").to_string()
        }
    };

    view! {
        <div class=if with_label { "field wishlist-suggest-field" } else { "wishlist-suggest-field" }>
            <Show when=move || with_label>
                <span class="field-label">{label}</span>
            </Show>
            <div class="wishlist-suggest-control">
            <input
                class="input"
                data-testid=test_id
                type="text"
                maxlength="120"
                autocomplete="off"
                aria-label=label
                aria-autocomplete="list"
                aria-busy=move || searching.get().to_string()
                placeholder=placeholder
                required=required
                prop:value=move || value.get()
                on:input=move |event| {
                    value.set(event_target_value(&event));
                    suggestions.set(Vec::new());
                    open.set(false);
                    searching.set(suggest_query_ready(&value.get_untracked()));
                    if let Some(tempo) = tempo {
                        tempo.set(String::new());
                    }
                    if let Some(musical_key) = musical_key {
                        musical_key.set(String::new());
                    }
                    if let Some(error) = error {
                        error.set(None);
                    }
                    job.schedule(refresh);
                }
                on:focus=move |_| {
                    focused.set(true);
                    if !suggestions.get().is_empty() {
                        open.set(true);
                    }
                }
                on:blur=move |_| {
                    focused.set(false);
                    open.set(false);
                    searching.set(false);
                    job.cancel();
                    lookup_missing_features(title, artist, tempo, musical_key, pending, None);
                }
                disabled=move || disabled.get()
            />
            <Show when=move || searching.get() && !open.get()>
                <span class="wishlist-suggest-spinner" aria-hidden="true"></span>
            </Show>
            </div>
            <Show when=move || (searching.get() && !open.get()) || (open.get() && !suggestions.get().is_empty())>
                <div
                    class="wishlist-suggest-list"
                    role="listbox"
                    data-testid=if title_field {
                        "wishlist-title-suggestions"
                    } else {
                        "wishlist-artist-suggestions"
                    }
                >
                    <Show when=move || searching.get() && !open.get()>
                        <p
                            class="muted wishlist-suggest-pending"
                            role="status"
                            data-testid="wishlist-suggest-pending"
                        >
                            {move || tr!("wishlist-suggest-pending")}
                        </p>
                    </Show>
                    <For
                        each=move || suggestions.get()
                        key=|item| match item {
                            Suggestion::Track { id, .. } => id.clone(),
                            Suggestion::Artist(name) => name.clone(),
                        }
                        children=move |item| {
                            let selected = item.clone();
                            view! {
                                <button
                                    class="wishlist-suggest-option"
                                    type="button"
                                    role="option"
                                    data-testid=if title_field {
                                        "wishlist-title-suggestion"
                                    } else {
                                        "wishlist-artist-suggestion"
                                    }
                                    disabled=move || disabled.get()
                                    on:mousedown=move |event| event.prevent_default()
                                    on:click=move |_| {
                                        match selected.clone() {
                                            Suggestion::Track { id, title: next_title, artist: next_artist } => {
                                                title.set(next_title);
                                                artist.set(next_artist);
                                                if let Some(tempo) = tempo {
                                                    tempo.set(String::new());
                                                }
                                                if let Some(musical_key) = musical_key {
                                                    musical_key.set(String::new());
                                                }
                                                fill_tempo_and_key(
                                                    title,
                                                    artist,
                                                    tempo,
                                                    musical_key,
                                                    pending,
                                                    error,
                                                    wishlist_lookup_track_features(id),
                                                );
                                            }
                                            Suggestion::Artist(name) => {
                                                artist.set(name.clone());
                                                if lookup_query_ready(&title.get_untracked(), &name) {
                                                    if let Some(tempo) = tempo {
                                                        tempo.set(String::new());
                                                    }
                                                    if let Some(musical_key) = musical_key {
                                                        musical_key.set(String::new());
                                                    }
                                                    fill_tempo_and_key(
                                                        title,
                                                        artist,
                                                        tempo,
                                                        musical_key,
                                                        pending,
                                                        error,
                                                        wishlist_lookup_song_features(
                                                            title.get_untracked(),
                                                            name,
                                                        ),
                                                    );
                                                } else {
                                                    if let Some(tempo) = tempo {
                                                        tempo.set(String::new());
                                                    }
                                                    if let Some(musical_key) = musical_key {
                                                        musical_key.set(String::new());
                                                    }
                                                }
                                            }
                                        }
                                        hide();
                                    }
                                >
                                    {match item {
                                        Suggestion::Track { title, artist, .. } => view! {
                                            <strong>{title}</strong>
                                            <span class="muted">{artist}</span>
                                        }.into_any(),
                                        Suggestion::Artist(name) => view! { {name} }.into_any(),
                                    }}
                                </button>
                            }
                        }
                    />
                </div>
            </Show>
        </div>
    }
}
