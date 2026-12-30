use crate::models::WishlistItem;
use crate::pages::wishlist::api::wishlist_update_song_information;
use leptos::prelude::*;
use leptos_fluent::tr;
use serde::{Deserialize, Serialize};

#[cfg(feature = "ssr")]
const LOOKUP_NOTES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];
#[cfg(feature = "ssr")]
const LOOKUP_NOT_FOUND: &str = "lookup_not_found";
#[cfg(feature = "ssr")]
const LOOKUP_QUERY_SHORT: &str = "lookup_query_short";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SongFeatureLookup {
    pub tempo: Option<i32>,
    pub musical_key: Option<String>,
}

pub(super) fn lookup_query_ready(title: &str, artist: &str) -> bool {
    suggest_query_ready(title) && suggest_query_ready(artist)
}

pub(super) fn suggest_query_ready(value: &str) -> bool {
    value.trim().chars().count() >= 3
}

#[cfg(feature = "ssr")]
fn musical_key_from_pitch(key: i32, mode: i32) -> Option<String> {
    let note = LOOKUP_NOTES.get(usize::try_from(key).ok()?)?;
    match mode {
        0 => Some(format!("{note} minor")),
        1 => Some(format!("{note} major")),
        _ => None,
    }
}

#[cfg(feature = "ssr")]
fn tempo_from_bpm(bpm: f64) -> Option<i32> {
    if !bpm.is_finite() {
        return None;
    }
    let rounded = bpm.round() as i32;
    (20..=300).contains(&rounded).then_some(rounded)
}

fn apply_saved_song(item: RwSignal<WishlistItem>, mut updated: WishlistItem) {
    let existing = item.get_untracked();
    updated.medley_id = existing.medley_id;
    updated.medley_position = existing.medley_position;
    updated.medley_size = existing.medley_size;
    updated.medley_created_by_id = existing.medley_created_by_id;
    updated.medley_created_by = existing.medley_created_by;
    updated.medley_name = existing.medley_name;
    updated.medley_category = existing.medley_category;
    updated.medley_labels = existing.medley_labels;
    updated.feedback = existing.feedback;
    item.set(updated);
}

pub(super) fn apply_lookup_to_fields(
    tempo: RwSignal<String>,
    musical_key: RwSignal<String>,
    lookup: &SongFeatureLookup,
) {
    if tempo.get_untracked().trim().is_empty()
        && let Some(value) = lookup.tempo
    {
        tempo.set(value.to_string());
    }
    if musical_key.get_untracked().trim().is_empty()
        && let Some(value) = lookup.musical_key.as_ref()
    {
        musical_key.set(value.clone());
    }
}

pub(super) fn lookup_error_text(error: &ServerFnError) -> String {
    let message = error.to_string();
    if message.contains("lookup_not_found") {
        tr!("wishlist-lookup-not-found").to_string()
    } else if message.contains("lookup_query_short") {
        tr!("wishlist-lookup-query-short").to_string()
    } else {
        tr!("wishlist-lookup-failed").to_string()
    }
}

#[server(WishlistLookupSongFeatures, "/api")]
pub(super) async fn wishlist_lookup_song_features(
    title: String,
    artist: String,
) -> Result<SongFeatureLookup, ServerFnError> {
    crate::auth::session::require_member().await?;
    let title = title.trim();
    let artist = artist.trim();
    if !lookup_query_ready(title, artist) {
        return Err(ServerFnError::new(LOOKUP_QUERY_SHORT));
    }

    let Some(track_id) = super::reccobeats::find_matching_track(title, artist)
        .await
        .map_err(ServerFnError::new)?
    else {
        return Err(ServerFnError::new(LOOKUP_NOT_FOUND));
    };
    features_for_track(&track_id)
        .await
        .map_err(ServerFnError::new)
}

#[server(WishlistLookupTrackFeatures, "/api")]
pub(super) async fn wishlist_lookup_track_features(
    track_id: String,
) -> Result<SongFeatureLookup, ServerFnError> {
    crate::auth::session::require_member().await?;
    features_for_track(&track_id)
        .await
        .map_err(ServerFnError::new)
}

#[cfg(feature = "ssr")]
async fn features_for_track(track_id: &str) -> Result<SongFeatureLookup, String> {
    let features = super::reccobeats::track_features(track_id).await?;
    let lookup = SongFeatureLookup {
        tempo: features.tempo.and_then(tempo_from_bpm),
        musical_key: features
            .key
            .zip(features.mode)
            .and_then(|(key, mode)| musical_key_from_pitch(key, mode)),
    };
    if lookup.tempo.is_none() && lookup.musical_key.is_none() {
        return Err(LOOKUP_NOT_FOUND.to_string());
    }
    Ok(lookup)
}

#[component]
pub(crate) fn SongFeatureLookupButton(
    title: Signal<String>,
    artist: Signal<String>,
    tempo: RwSignal<String>,
    musical_key: RwSignal<String>,
    disabled: Signal<bool>,
    #[prop(optional)] test_id: Option<&'static str>,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let error = RwSignal::new(Option::<String>::None);
    let test_id = test_id.unwrap_or("wishlist-lookup-features");
    let can_lookup = Signal::derive(move || lookup_query_ready(&title.get(), &artist.get()));

    let lookup = move |_| {
        if pending.get() || disabled.get() || !can_lookup.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        let title_value = title.get();
        let artist_value = artist.get();
        leptos::task::spawn_local(async move {
            match wishlist_lookup_song_features(title_value.clone(), artist_value.clone()).await {
                Ok(result) => {
                    if title.get() == title_value && artist.get() == artist_value {
                        apply_lookup_to_fields(tempo, musical_key, &result);
                    }
                }
                Err(message) => {
                    if title.get() == title_value && artist.get() == artist_value {
                        error.set(Some(lookup_error_text(&message)));
                    }
                }
            }
            pending.set(false);
        });
    };

    view! {
        <div class="wishlist-feature-lookup">
            <button
                class="btn btn-ghost btn-sm"
                type="button"
                data-testid=test_id
                disabled=move || disabled.get() || pending.get() || !can_lookup.get()
                on:click=lookup
            >
                {move || {
                    if pending.get() {
                        tr!("wishlist-lookup-pending")
                    } else {
                        tr!("wishlist-lookup-features")
                    }
                }}
            </button>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert" data-testid="wishlist-lookup-error">
                    {move || error.get().unwrap_or_default()}
                </p>
            </Show>
        </div>
    }
}

#[component]
pub(crate) fn SongFeatureLookupSaveButton(
    item: RwSignal<WishlistItem>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let can_lookup = Signal::derive(move || {
        let current = item.get();
        lookup_query_ready(
            &current.title,
            current.artist.as_deref().unwrap_or_default(),
        )
    });

    let lookup = move |_| {
        if pending.get() || !can_lookup.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        let current = item.get_untracked();
        leptos::task::spawn_local(async move {
            match wishlist_lookup_song_features(
                current.title.clone(),
                current.artist.clone().unwrap_or_default(),
            )
            .await
            {
                Ok(result) => {
                    let latest = item.get_untracked();
                    if latest.title == current.title && latest.artist == current.artist {
                        let tempo = current
                            .tempo
                            .map(|value| value.to_string())
                            .or_else(|| result.tempo.map(|value| value.to_string()))
                            .unwrap_or_default();
                        let musical_key = current
                            .musical_key
                            .clone()
                            .or(result.musical_key)
                            .unwrap_or_default();
                        match wishlist_update_song_information(
                            current.id,
                            current.link.clone().unwrap_or_default(),
                            tempo,
                            musical_key,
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
    };

    view! {
        <button
            class="btn btn-ghost btn-sm"
            type="button"
            data-testid="wishlist-song-lookup-features"
            disabled=move || pending.get() || !can_lookup.get()
            on:click=lookup
        >
            {move || {
                if pending.get() {
                    tr!("wishlist-lookup-pending")
                } else {
                    tr!("wishlist-lookup-features")
                }
            }}
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "ssr")]
    #[test]
    fn maps_pitch_and_mode_to_wishlist_keys() {
        assert_eq!(musical_key_from_pitch(4, 0).as_deref(), Some("E minor"));
        assert_eq!(musical_key_from_pitch(11, 1).as_deref(), Some("B major"));
        assert_eq!(musical_key_from_pitch(2, 0).as_deref(), Some("D minor"));
        assert_eq!(musical_key_from_pitch(1, 1).as_deref(), Some("Db major"));
        assert_eq!(musical_key_from_pitch(6, 1).as_deref(), Some("Gb major"));
        assert_eq!(musical_key_from_pitch(10, 0).as_deref(), Some("Bb minor"));
        assert_eq!(musical_key_from_pitch(-1, 0), None);
        assert_eq!(musical_key_from_pitch(4, 2), None);
    }

    #[cfg(feature = "ssr")]
    #[test]
    fn rounds_and_limits_tempo() {
        assert_eq!(tempo_from_bpm(105.173), Some(105));
        assert_eq!(tempo_from_bpm(168.6), Some(169));
        assert_eq!(tempo_from_bpm(19.4), None);
        assert_eq!(tempo_from_bpm(301.0), None);
        assert_eq!(tempo_from_bpm(f64::NAN), None);
    }

    #[test]
    fn requires_title_and_artist_length() {
        assert!(lookup_query_ready("Hey", "Muse"));
        assert!(!lookup_query_ready("Go", "Muse"));
        assert!(!lookup_query_ready("Hey", "U2"));
    }
}
