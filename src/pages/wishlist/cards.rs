use super::metadata::SongMetadataBadges;
use crate::models::{ProgramEntryRef, SongMetadataAssignment, WishlistItem};
use leptos::prelude::*;
use leptos_fluent::tr;

/// Song or medley body used on the program and plan boards.
#[component]
pub(crate) fn CatalogEntryCard(
    entry: ProgramEntryRef,
    songs: Signal<Vec<WishlistItem>>,
    href: String,
) -> impl IntoView {
    match entry {
        ProgramEntryRef::Song(_) => view! {
            <div class="wishlist-item-line">
                {move || songs.get().into_iter().next().map(|song| view! {
                    <SongCardBody item=song href=href.clone()/>
                })}
            </div>
        }
        .into_any(),
        ProgramEntryRef::Medley(_) => view! { <MedleyCardInner songs href=href/> }.into_any(),
    }
}

/// Title, artist and labels of one song, matching the wishlist board.
#[component]
pub(crate) fn SongCardBody(
    item: WishlistItem,
    #[prop(optional)] href: Option<String>,
    #[prop(optional)] extra: Option<AnyView>,
) -> impl IntoView {
    let title = item.title.clone();
    let artist = item.artist.clone();
    let show_artist = artist.clone();
    let labels = item.labels.clone();
    view! {
        <div class="wishlist-song-summary">
            <div>
                <h3>
                    {match href {
                        Some(href) => view! {
                            <a
                                class="wishlist-item-title-link"
                                href=href
                                data-testid="wishlist-open-details"
                            >
                                {title.clone()}
                            </a>
                        }.into_any(),
                        None => view! { <span class="wishlist-item-title-link">{title.clone()}</span> }.into_any(),
                    }}
                </h3>
                <Show when=move || show_artist.is_some()>
                    <span class="wishlist-artist">{artist.clone()}</span>
                </Show>
            </div>
            <SongMetadataBadges assignment=Signal::derive(move || SongMetadataAssignment {
                category: None,
                labels: labels.clone(),
            })/>
            {extra}
        </div>
    }
    .into_any()
}

/// Collapsible medley header and compact song list, matching the wishlist board.
#[component]
pub(crate) fn MedleyCardInner(
    songs: Signal<Vec<WishlistItem>>,
    #[prop(optional)] href: Option<String>,
) -> impl IntoView {
    let expanded = RwSignal::new(true);
    let medley_name = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default()
    });
    let medley_metadata = Signal::derive(move || {
        songs
            .get()
            .first()
            .map(|item| SongMetadataAssignment {
                category: None,
                labels: item.medley_labels.clone(),
            })
            .unwrap_or(SongMetadataAssignment {
                category: None,
                labels: Vec::new(),
            })
    });
    let song_count = Memo::new(move |_| songs.get().len());
    view! {
        <header class="collapsable wishlist-medley-header">
            <button
                class="wishlist-medley-toggle"
                type="button"
                aria-expanded=move || expanded.get().to_string()
                aria-label=move || if expanded.get() {
                    tr!("wishlist-medley-collapse")
                } else {
                    tr!("wishlist-medley-expand")
                }
                on:click=move |_| expanded.update(|expanded| *expanded = !*expanded)
                data-testid="medley-expand-button"
            >
                <span aria-hidden="true">{move || if expanded.get() { "▾" } else { "▸" }}</span>
            </button>
            <div class="wishlist-medley-heading">
                <h3>
                    {match href.clone() {
                        Some(href) => view! {
                            <a href=href data-testid="wishlist-open-medley-details">
                                {move || medley_name.get()}
                            </a>
                        }.into_any(),
                        None => view! { <span>{move || medley_name.get()}</span> }.into_any(),
                    }}
                </h3>
                <span class="wishlist-medley-song-count">
                    {move || tr!("wishlist-medley-song-count", {"count" => song_count.get().to_string()})}
                </span>
                <SongMetadataBadges assignment=medley_metadata />
            </div>
        </header>
        <Show when=move || expanded.get()>
            <div class="wishlist-medley-songs is-compact">
                <For
                    each=move || songs.get()
                    key=|item| (item.id, item.medley_position)
                    children=move |item| {
                        let title = item.title.clone();
                        let artist = item.artist.clone();
                        let show_artist = artist.clone();
                        view! {
                            <div
                                class="wishlist-medley-song-preview"
                                data-song-name=title.clone()
                            >
                                <span>{title.clone()}</span>
                                <Show when=move || show_artist.is_some()>
                                    <span class="wishlist-artist">{artist.clone()}</span>
                                </Show>
                            </div>
                        }
                    }
                />
            </div>
        </Show>
    }
}
