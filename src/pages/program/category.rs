use super::{
    drag::category_key,
    layout::{category_entries, category_rounds},
    round::{ProgramNewRoundDrop, ProgramRoundSection},
};
use crate::models::{ProgramEntryRef, ProgramRound, WishlistItem};
use crate::pages::wishlist::cards::{MedleyCardInner, SongCardBody};
use leptos::prelude::*;

#[component]
pub(super) fn ProgramCategory(
    category_id: Option<uuid::Uuid>,
    name: String,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    on_dissolve_round: Callback<uuid::Uuid>,
) -> impl IntoView {
    let entries = Memo::new(move |_| category_entries(&items.get(), category_id));
    let rounds_in_category = Memo::new(move |_| category_rounds(&rounds.get(), category_id));

    view! {
        <section
            class="wishlist-category-group"
            data-program-category=category_key(category_id)
            data-testid="program-category"
        >
            <div class="wishlist-category-header">
                <h3>{name}</h3>
                <span class="wishlist-category-count">{move || entries.get().len().to_string()}</span>
            </div>
            <For
                each=move || rounds_in_category.get()
                key=|round| round.id
                children=move |round| {
                    view! {
                        <ProgramRoundSection
                            category_id
                            round_id=Some(round.id)
                            items
                            rounds
                            on_move_round
                            on_dissolve_round
                        />
                    }
                }
            />
            <ProgramNewRoundDrop category_id/>
            <ProgramRoundSection
                category_id
                round_id=None
                items
                rounds
                on_move_round
                on_dissolve_round
            />
        </section>
    }
}

pub(super) fn program_detail_href(entry: ProgramEntryRef) -> String {
    match entry {
        ProgramEntryRef::Song(id) => format!("/wishlist/song/{id}?from=program"),
        ProgramEntryRef::Medley(id) => format!("/wishlist/medley/{id}?from=program"),
    }
}

/// Song or medley card, using the same layout as the wishlist.
#[component]
pub(super) fn ProgramEntryView(entry: ProgramEntryRef, songs: Vec<WishlistItem>) -> impl IntoView {
    let href = program_detail_href(entry);
    match entry {
        ProgramEntryRef::Song(_) => {
            let song = songs.into_iter().next().unwrap_or_else(|| unreachable!());
            view! {
                <div class="wishlist-item-line">
                    <SongCardBody item=song href=href/>
                </div>
            }
            .into_any()
        }
        ProgramEntryRef::Medley(_) => {
            let songs = RwSignal::new(songs);
            view! { <MedleyCardInner songs=songs.into() href=href/> }.into_any()
        }
    }
}
