use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, watch};
use uuid::Uuid;

const LOOKUP_FAILED: &str = "lookup_failed";
const SUGGEST_CANCELLED: &str = "suggest_cancelled";
const SEARCH_SIZE: &str = "10";
const TITLE_SEARCH_SIZE: &str = "20";
const SUGGEST_SEARCH_SIZE: &str = "8";
const SUGGEST_FALLBACK_SIZE: &str = "12";
const SUGGEST_LIMIT: usize = 6;
const CACHE_TTL: Duration = Duration::from_secs(45);

#[derive(Clone, Deserialize)]
pub(super) struct ReccoTrack {
    pub id: String,
    #[serde(rename = "trackTitle")]
    pub track_title: String,
    pub artists: Vec<ReccoArtist>,
}

#[derive(Clone, Deserialize)]
pub(super) struct ReccoArtist {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
pub(super) struct AudioFeatures {
    pub tempo: Option<f64>,
    pub key: Option<i32>,
    pub mode: Option<i32>,
}

#[derive(Deserialize)]
struct ReccoContent<T> {
    content: Vec<T>,
}

#[derive(Clone)]
struct SuggestCancel {
    updates: watch::Receiver<u64>,
    generation: u64,
}

tokio::task_local! {
    static SUGGEST_CANCEL: SuggestCancel;
}

type SearchCache<T> = Mutex<HashMap<String, (Instant, Vec<T>)>>;
type SuggestSenders = Mutex<HashMap<Uuid, watch::Sender<u64>>>;

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("song lookup client")
    })
}

fn request_limit() -> &'static Semaphore {
    static LIMIT: OnceLock<Semaphore> = OnceLock::new();
    LIMIT.get_or_init(|| Semaphore::new(1))
}

fn suggest_sender(member_id: Uuid) -> watch::Sender<u64> {
    static SENDERS: OnceLock<SuggestSenders> = OnceLock::new();
    let mut senders = SENDERS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    senders
        .entry(member_id)
        .or_insert_with(|| watch::channel(0).0)
        .clone()
}

fn suggest_is_current() -> bool {
    SUGGEST_CANCEL
        .try_with(|cancel| *cancel.updates.borrow() == cancel.generation)
        .unwrap_or(true)
}

async fn unless_cancelled<T>(fut: impl std::future::Future<Output = T>) -> Result<T, String> {
    let Ok(mut updates) = SUGGEST_CANCEL.try_with(|cancel| cancel.updates.clone()) else {
        return Ok(fut.await);
    };
    tokio::select! {
        value = fut => Ok(value),
        _ = updates.changed() => Err(SUGGEST_CANCELLED.to_string()),
    }
}

pub(super) async fn run_suggest_search<T: Default>(
    member_id: Uuid,
    search: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let sender = suggest_sender(member_id);
    let mut generation = 0;
    sender.send_modify(|value| {
        *value = value.saturating_add(1);
        generation = *value;
    });
    match SUGGEST_CANCEL
        .scope(
            SuggestCancel {
                updates: sender.subscribe(),
                generation,
            },
            search,
        )
        .await
    {
        Err(error) if error == SUGGEST_CANCELLED => Ok(T::default()),
        other => other,
    }
}

async fn send_with_retry(request: reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
    for attempt in 0..5 {
        if !suggest_is_current() {
            return Err(SUGGEST_CANCELLED.to_string());
        }
        if attempt > 0 {
            unless_cancelled(tokio::time::sleep(Duration::from_millis(
                700 * attempt as u64,
            )))
            .await?;
        }
        let permit = unless_cancelled(request_limit().acquire())
            .await?
            .map_err(|_| LOOKUP_FAILED.to_string())?;
        if !suggest_is_current() {
            return Err(SUGGEST_CANCELLED.to_string());
        }
        let Some(retry) = request.try_clone() else {
            return Err(LOOKUP_FAILED.to_string());
        };
        let send_result = unless_cancelled(retry.send()).await?;
        drop(permit);
        match send_result {
            Ok(response) if response.status() != reqwest::StatusCode::TOO_MANY_REQUESTS => {
                return Ok(response);
            }
            Ok(_) => tracing::warn!("ReccoBeats rate limited the song lookup"),
            Err(error) => tracing::warn!(%error, "Could not reach ReccoBeats"),
        }
    }
    Err(LOOKUP_FAILED.to_string())
}

async fn read_json<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T, String> {
    if !response.status().is_success() {
        tracing::warn!(status = %response.status(), "ReccoBeats request failed");
        return Err(LOOKUP_FAILED.to_string());
    }
    response.json::<T>().await.map_err(|error| {
        tracing::warn!(%error, "Could not decode ReccoBeats response");
        LOOKUP_FAILED.to_string()
    })
}

fn track_cache() -> &'static SearchCache<ReccoTrack> {
    static CACHE: OnceLock<SearchCache<ReccoTrack>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn artist_cache() -> &'static SearchCache<ReccoArtist> {
    static CACHE: OnceLock<SearchCache<ReccoArtist>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cached_search<T: Clone>(cache: &SearchCache<T>, key: &str) -> Option<Vec<T>> {
    let cache = cache.lock().ok()?;
    let (stored_at, values) = cache.get(key)?;
    (stored_at.elapsed() < CACHE_TTL).then(|| values.clone())
}

fn store_search<T: Clone>(cache: &SearchCache<T>, key: String, values: &[T]) {
    if let Ok(mut cache) = cache.lock() {
        cache.retain(|_, (stored_at, _)| stored_at.elapsed() < CACHE_TTL);
        cache.insert(key, (Instant::now(), values.to_vec()));
    }
}

async fn get_content<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<Vec<T>, String> {
    Ok(
        read_json::<ReccoContent<T>>(send_with_retry(request).await?)
            .await?
            .content,
    )
}

async fn search_tracks(
    title: &str,
    artist: Option<&str>,
    size: &str,
) -> Result<Vec<ReccoTrack>, String> {
    let cache_key = format!("search:{title}:{}:{size}", artist.unwrap_or(""));
    if let Some(tracks) = cached_search(track_cache(), &cache_key) {
        return Ok(tracks);
    }
    let mut request = http_client()
        .get("https://api.reccobeats.com/v1/track/search")
        .query(&[("searchText", title), ("size", size)]);
    if let Some(artist) = artist {
        request = request.query(&[("artist", artist)]);
    }
    let tracks = get_content(request).await?;
    store_search(track_cache(), cache_key, &tracks);
    Ok(tracks)
}

async fn search_artists(query: &str) -> Result<Vec<ReccoArtist>, String> {
    if let Some(artists) = cached_search(artist_cache(), query) {
        return Ok(artists);
    }
    let artists = get_content(
        http_client()
            .get("https://api.reccobeats.com/v1/artist/search")
            .query(&[("searchText", query), ("size", "8")]),
    )
    .await?;
    store_search(artist_cache(), query.to_string(), &artists);
    Ok(artists)
}

async fn artist_tracks(artist_id: &str) -> Result<Vec<ReccoTrack>, String> {
    get_content(
        http_client()
            .get(format!(
                "https://api.reccobeats.com/v1/artist/{artist_id}/track"
            ))
            .query(&[("size", "50"), ("page", "0")]),
    )
    .await
}

pub(super) async fn track_features(track_id: &str) -> Result<AudioFeatures, String> {
    let response = send_with_retry(http_client().get(format!(
        "https://api.reccobeats.com/v1/track/{track_id}/audio-features"
    )))
    .await?;
    read_json(response).await
}

async fn find_artist(query: &str) -> Result<Option<ReccoArtist>, String> {
    let artists = search_artists(query).await?;
    Ok(artists
        .iter()
        .find(|artist| names_equal(&artist.name, query))
        .or_else(|| {
            artists
                .iter()
                .find(|artist| artist_close(&artist.name, query))
        })
        .cloned())
}

async fn matched_search(
    query: &str,
    artist_filter: Option<&str>,
    size: &str,
    title: &str,
    artist: &str,
) -> Result<Option<String>, String> {
    Ok(matched_track(
        &search_tracks(query, artist_filter, size).await?,
        title,
        artist,
    )
    .map(|track| track.id))
}

pub(super) async fn find_matching_track(
    title: &str,
    artist: &str,
) -> Result<Option<String>, String> {
    if let Some(id) = matched_search(title, Some(artist), SEARCH_SIZE, title, artist).await? {
        return Ok(Some(id));
    }
    if let Some(id) = matched_search(title, None, TITLE_SEARCH_SIZE, title, artist).await? {
        return Ok(Some(id));
    }

    let Some(found_artist) = find_artist(artist).await? else {
        return Ok(None);
    };
    if !found_artist.name.eq_ignore_ascii_case(artist)
        && let Some(id) =
            matched_search(title, Some(&found_artist.name), SEARCH_SIZE, title, artist).await?
    {
        return Ok(Some(id));
    }

    for word in title_search_words(title) {
        if word.eq_ignore_ascii_case(title) {
            continue;
        }
        if let Some(id) =
            matched_search(&word, Some(&found_artist.name), SEARCH_SIZE, title, artist).await?
        {
            return Ok(Some(id));
        }
    }

    Ok(matched_track(&artist_tracks(&found_artist.id).await?, title, artist).map(|track| track.id))
}

pub(super) async fn suggest_tracks(title: &str, artist: &str) -> Result<Vec<ReccoTrack>, String> {
    let artist_filter = (artist.chars().count() >= 3).then_some(artist);
    let mut tracks = search_tracks(title, artist_filter, SUGGEST_SEARCH_SIZE).await?;
    if artist_filter.is_some() {
        let matches_query = |track: &ReccoTrack| {
            artist_matches(track, artist) && titles_close(&track.track_title, title)
        };
        tracks.retain(matches_query);
        if tracks.is_empty() {
            tracks = search_tracks(title, None, SUGGEST_FALLBACK_SIZE).await?;
            tracks.retain(matches_query);
        }
        if tracks.is_empty()
            && let Some(found) = find_artist(artist).await?
            && let Some(word) = title.split_whitespace().last()
            && word.chars().count() >= 3
        {
            tracks = search_tracks(word, Some(&found.name), SUGGEST_SEARCH_SIZE).await?;
            tracks.retain(|track| titles_close(&track.track_title, title));
        }
    }
    Ok(unique_tracks(tracks))
}

pub(super) async fn suggest_artists(artist: &str, title: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    if title.chars().count() >= 3 {
        let tracks = search_tracks(title, Some(artist), SUGGEST_SEARCH_SIZE).await?;
        for track in tracks {
            for candidate in track.artists {
                push_artist_name(&mut names, candidate.name, artist);
            }
        }
        if names.is_empty()
            && let Some(found) = find_artist(artist).await?
        {
            push_artist_name(&mut names, found.name, artist);
        }
    }
    for candidate in search_artists(artist).await? {
        push_artist_name(&mut names, candidate.name, artist);
    }
    let query = artist.to_lowercase();
    names.sort_by_key(|name| artist_rank(name, artist));
    if names
        .iter()
        .any(|name| name.to_lowercase().starts_with(&query))
    {
        names.retain(|name| name.to_lowercase().starts_with(&query));
    }
    names.truncate(SUGGEST_LIMIT);
    Ok(names)
}

fn unique_tracks(tracks: Vec<ReccoTrack>) -> Vec<ReccoTrack> {
    let mut unique = Vec::new();
    for track in tracks {
        let Some(artist) = track.artists.first() else {
            continue;
        };
        if artist.name.is_empty() {
            continue;
        }
        if unique.iter().any(|existing: &ReccoTrack| {
            names_equal(&existing.track_title, &track.track_title)
                && existing
                    .artists
                    .first()
                    .is_some_and(|existing_artist| names_equal(&existing_artist.name, &artist.name))
        }) {
            continue;
        }
        unique.push(track);
        if unique.len() == SUGGEST_LIMIT {
            break;
        }
    }
    unique
}

fn push_artist_name(names: &mut Vec<String>, name: String, query: &str) {
    if name.trim().is_empty() {
        return;
    }
    if !(artist_close(&name, query) || name.to_lowercase().contains(&query.to_lowercase())) {
        return;
    }
    if names
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&name))
    {
        return;
    }
    names.push(name);
}

fn artist_rank(name: &str, query: &str) -> (u8, usize) {
    let name_lower = name.to_lowercase();
    let query_lower = query.to_lowercase();
    let rank = if name.eq_ignore_ascii_case(query) {
        0
    } else if name_lower.starts_with(&query_lower) {
        1
    } else if name_lower.contains(&query_lower) {
        2
    } else {
        3
    };
    (rank, name.len())
}

fn matched_track(tracks: &[ReccoTrack], title: &str, artist: &str) -> Option<ReccoTrack> {
    tracks
        .iter()
        .filter(|track| titles_close(&track.track_title, title) && artist_matches(track, artist))
        .min_by_key(|track| {
            (
                u8::from(!names_equal(&track.track_title, title)),
                u8::from(
                    !track
                        .artists
                        .iter()
                        .any(|candidate| names_equal(&candidate.name, artist)),
                ),
                track.track_title.len(),
            )
        })
        .cloned()
}

fn titles_close(left: &str, right: &str) -> bool {
    if names_equal(left, right) {
        return true;
    }
    let left = normalize_name(left).replace('8', "ate").replace('0', "o");
    let right = normalize_name(right).replace('8', "ate").replace('0', "o");
    if left.is_empty() || right.is_empty() {
        return false;
    }
    if left == right {
        return true;
    }
    if left.contains(&right) || right.contains(&left) {
        return left.len().min(right.len()) >= 4;
    }
    close_enough(&left, &right)
}

fn artist_matches(track: &ReccoTrack, artist: &str) -> bool {
    track
        .artists
        .iter()
        .any(|candidate| artist_close(&candidate.name, artist))
}

fn artist_close(name: &str, query: &str) -> bool {
    if names_close(name, query) {
        return true;
    }
    name.split(['&', ',', '/']).any(|part| {
        let part = part.split(" feat").next().unwrap_or(part).trim();
        names_close(part, query)
            || part
                .split_whitespace()
                .next()
                .is_some_and(|token| names_equal(token, query))
    })
}

fn names_equal(left: &str, right: &str) -> bool {
    left.trim().eq_ignore_ascii_case(right.trim())
}

fn names_close(left: &str, right: &str) -> bool {
    let left = normalize_name(left);
    let right = normalize_name(right);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    if left == right {
        return true;
    }
    if left.len().min(right.len()) >= 3 && (left.contains(&right) || right.contains(&left)) {
        return true;
    }
    close_enough(&left, &right)
}

fn close_enough(left: &str, right: &str) -> bool {
    let max_len = left.len().max(right.len());
    let allowed = if max_len >= 8 {
        2
    } else if max_len >= 5 {
        1
    } else {
        0
    };
    damerau_levenshtein(left, right) <= allowed
}

fn normalize_name(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn title_search_words(title: &str) -> Vec<String> {
    title
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_string()
        })
        .filter(|word| word.chars().count() >= 3)
        .collect()
}

fn damerau_levenshtein(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let mut prev_prev = vec![0; right.len() + 1];
    let mut prev: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0; right.len() + 1];
    for (i, left_ch) in left.iter().enumerate() {
        current[0] = i + 1;
        for (j, right_ch) in right.iter().enumerate() {
            let cost = usize::from(left_ch != right_ch);
            current[j + 1] = (prev[j + 1] + 1).min(current[j] + 1).min(prev[j] + cost);
            if i > 0 && j > 0 && *left_ch == right[j - 1] && left[i - 1] == *right_ch {
                current[j + 1] = current[j + 1].min(prev_prev[j - 1] + 1);
            }
        }
        prev_prev.clone_from(&prev);
        prev.clone_from(&current);
    }
    prev[right.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, title: &str, artist: &str) -> ReccoTrack {
        ReccoTrack {
            id: id.into(),
            track_title: title.into(),
            artists: vec![ReccoArtist {
                id: format!("{id}-artist"),
                name: artist.into(),
            }],
        }
    }

    #[test]
    fn prefers_exact_title_and_artist_match() {
        let tracks = vec![
            track("live", "Master of Puppets (Live)", "Metallica"),
            track("studio", "Master of Puppets", "Metallica"),
        ];
        let picked = matched_track(&tracks, "Master of Puppets", "Metallica").unwrap();
        assert_eq!(picked.id, "studio");
    }

    #[test]
    fn matches_common_title_and_artist_spellings() {
        assert!(titles_close("Sk8er Boi", "Skater Boi"));
        assert!(titles_close("Hey!", "Hey"));
        assert!(artist_close("Sershen&Zaritskaya", "Serhsen"));
        assert!(!artist_close("Gossip", "Serhsen"));
        assert!(!artist_close("The Beatles", "The Who"));
        let tracks = vec![
            track("cover", "Skater Boi", "Piano Tribute Players"),
            track("original", "Sk8er Boi", "Avril Lavigne"),
        ];
        let picked = matched_track(&tracks, "Skater Boi", "Avril Lavigne").unwrap();
        assert_eq!(picked.id, "original");
    }
}
