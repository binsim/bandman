use super::api::{program_create_round, program_save_layout};
use super::drag::ENTRY_ATTR;
#[cfg(feature = "hydrate")]
use super::drag::entry_key;
#[cfg(feature = "hydrate")]
use super::drag::{
    DropTarget, ProgramDragKind, drop_round_index_at, drop_round_on_no_round, drop_target_at,
    preview_dragged_item,
};
#[cfg(feature = "hydrate")]
use super::layout::dissolve_round;
use super::{
    drag::{ProgramDrag, ROUND_ATTR, category_key, category_selector},
    layout::{
        apply_drop, category_entries, category_layout, category_round_ids, drop_empty_rounds,
        entry_category_id, item_matches_entry, move_entry_by, move_round_to, place_entry,
    },
    round::{ProgramNewRoundDrop, ProgramRoundSection},
};
#[cfg(feature = "hydrate")]
use crate::pages::drag_session::listen_pointer_drag;
use crate::pages::list_reorder::{animate_reorder, item_tops};
#[cfg(feature = "hydrate")]
use crate::pages::list_reorder::{bump_reorder_generation, clear_item_shifts};
use crate::{
    models::{ProgramEntryRef, ProgramRound, WishlistItem},
    pages::wishlist::cards::{MedleyCardInner, SongCardBody},
};
use leptos::prelude::*;
use leptos_fluent::tr;

pub(super) use super::layout::category_entry_slots;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlaceTarget {
    NoRound,
    Round(uuid::Uuid),
    NewRound,
}

#[derive(Clone, Copy)]
pub(super) struct ProgramEntryActions {
    pub(super) move_entry: Callback<(ProgramEntryRef, i32)>,
    pub(super) open_place: Callback<ProgramEntryRef>,
    pub(super) place_entry: Callback<(ProgramEntryRef, PlaceTarget)>,
}

fn create_round_with_entry(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    category_id: Option<uuid::Uuid>,
    entry: ProgramEntryRef,
    save_category: Callback<Option<uuid::Uuid>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
    let previous = item_tops(&category_selector(category_id), ENTRY_ATTR);
    leptos::task::spawn_local(async move {
        match program_create_round(category_id, None).await {
            Ok(round) => {
                let round_id = round.id;
                rounds.update(|rounds| rounds.push(round));
                items.update(|items| {
                    apply_drop(
                        items,
                        &rounds.get_untracked(),
                        category_id,
                        entry,
                        Some(round_id),
                        0,
                    );
                });
                rounds.update(|rounds| {
                    drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                });
                animate_reorder(previous, None, ENTRY_ATTR);
                save_category.run(category_id);
            }
            Err(error) => {
                save_error.set(Some(error.to_string()));
                reload.run(());
            }
        }
    });
}

#[component]
pub(super) fn ProgramListing(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    categories: Vec<crate::models::SongCategory>,
    reload: Callback<()>,
) -> impl IntoView {
    let drag = RwSignal::new(Option::<ProgramDrag>::None);
    provide_context(drag);
    let suppress_round_edit = RwSignal::new(false);
    provide_context(suppress_round_edit);
    let save_error = RwSignal::new(Option::<String>::None);
    #[cfg(feature = "hydrate")]
    let drag_snapshot = StoredValue::new(None::<(Vec<WishlistItem>, Vec<ProgramRound>)>);
    #[cfg(feature = "hydrate")]
    let last_entry_target = StoredValue::new(None::<DropTarget>);
    #[cfg(feature = "hydrate")]
    let last_round_index = StoredValue::new(None::<usize>);
    #[cfg(feature = "hydrate")]
    let last_round_dissolve = StoredValue::new(false);

    // Saves run one after another, each with the latest layout, so a fast second
    // change cannot be overwritten by the response of an earlier save.
    let save_running = StoredValue::new(false);
    let save_queued = StoredValue::new(None::<Option<uuid::Uuid>>);
    let save_category = StoredValue::new(None::<Callback<Option<uuid::Uuid>>>);
    save_category.set_value(Some(Callback::new(
        move |category_id: Option<uuid::Uuid>| {
            if save_running.get_value() {
                save_queued.set_value(Some(category_id));
                return;
            }
            save_running.set_value(true);
            let layout =
                category_layout(&items.get_untracked(), &rounds.get_untracked(), category_id);
            save_error.set(None);
            leptos::task::spawn_local(async move {
                if let Err(error) = program_save_layout(category_id, Some(layout)).await {
                    save_error.set(Some(error.to_string()));
                    reload.run(());
                }
                save_running.set_value(false);
                if let Some(next) = save_queued.get_value() {
                    save_queued.set_value(None);
                    if let Some(save) = save_category.get_value() {
                        save.run(next);
                    }
                }
            });
        },
    )));
    let save_category = Callback::new(move |category_id: Option<uuid::Uuid>| {
        if let Some(save) = save_category.get_value() {
            save.run(category_id);
        }
    });

    #[cfg(feature = "hydrate")]
    {
        listen_pointer_drag(
            drag,
            true,
            move |next| {
                if drag_snapshot.get_value().is_none() {
                    drag_snapshot.set_value(Some((items.get_untracked(), rounds.get_untracked())));
                    last_entry_target.set_value(None);
                    last_round_index.set_value(None);
                    last_round_dissolve.set_value(false);
                }
                match next.payload {
                    ProgramDragKind::Entry { entry, category_id } => {
                        if let Some(target) = drop_target_at(next.x, next.y, category_id, entry) {
                            last_entry_target.set_value(Some(target));
                            if !target.new_round {
                                let previous =
                                    item_tops(&category_selector(category_id), ENTRY_ATTR);
                                let before = items.get_untracked();
                                items.update(|items| {
                                    apply_drop(
                                        items,
                                        &rounds.get_untracked(),
                                        category_id,
                                        entry,
                                        target.round_id,
                                        target.index,
                                    );
                                });
                                if items.get_untracked() != before {
                                    animate_reorder(previous, Some(&entry_key(entry)), ENTRY_ATTR);
                                }
                            }
                        }
                    }
                    ProgramDragKind::Round {
                        round_id,
                        category_id,
                    } => {
                        if drop_round_on_no_round(next.x, next.y, category_id) {
                            last_round_dissolve.set_value(true);
                            if let Some((_, old_rounds)) = drag_snapshot.get_value()
                                && rounds.get_untracked() != old_rounds
                            {
                                let previous =
                                    item_tops(&category_selector(category_id), ROUND_ATTR);
                                rounds.set(old_rounds);
                                animate_reorder(previous, Some(&round_id.to_string()), ROUND_ATTR);
                            }
                        } else if let Some(index) =
                            drop_round_index_at(next.x, next.y, category_id, round_id)
                        {
                            last_round_dissolve.set_value(false);
                            last_round_index.set_value(Some(index));
                            let previous = item_tops(&category_selector(category_id), ROUND_ATTR);
                            let before = rounds.get_untracked();
                            rounds.update(|rounds| {
                                move_round_to(rounds, round_id, index);
                            });
                            if rounds.get_untracked() != before {
                                animate_reorder(previous, Some(&round_id.to_string()), ROUND_ATTR);
                            }
                        }
                    }
                }
                preview_dragged_item(next);
                #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
                {
                    let generation = crate::pages::list_reorder::reorder_generation();
                    crate::pages::list_reorder::queue_microtask(move || {
                        if crate::pages::list_reorder::reorder_generation() == generation
                            && let Some(drag) = drag.get_untracked()
                        {
                            preview_dragged_item(drag);
                        }
                    });
                }
            },
            move |current, x, y| {
                bump_reorder_generation();
                let category_id = current.payload.category_id();
                let finish_preview = || {
                    clear_item_shifts(&category_selector(category_id), ENTRY_ATTR);
                    clear_item_shifts(&category_selector(category_id), ROUND_ATTR);
                    drag_snapshot.set_value(None);
                };
                let restore_snapshot = || {
                    if let Some((old_items, old_rounds)) = drag_snapshot.get_value() {
                        items.set(old_items);
                        rounds.set(old_rounds);
                    }
                    finish_preview();
                };
                if !current.dragging {
                    drag_snapshot.set_value(None);
                    return;
                }
                match current.payload {
                    ProgramDragKind::Round {
                        round_id,
                        category_id,
                    } => {
                        suppress_round_edit.set(true);
                        if drop_round_on_no_round(x, y, category_id)
                            || last_round_dissolve.get_value()
                        {
                            restore_snapshot();
                            let mut next_items = items.get_untracked();
                            let mut next_rounds = rounds.get_untracked();
                            dissolve_round(
                                &mut next_items,
                                &mut next_rounds,
                                round_id,
                                category_id,
                            );
                            items.set(next_items);
                            rounds.set(next_rounds);
                            save_category.run(category_id);
                            return;
                        }
                        let Some(index) = drop_round_index_at(x, y, category_id, round_id)
                            .or_else(|| last_round_index.get_value())
                        else {
                            restore_snapshot();
                            return;
                        };
                        let mut category_id = None;
                        rounds.update(|rounds| {
                            category_id = move_round_to(rounds, round_id, index);
                        });
                        finish_preview();
                        save_category.run(category_id);
                    }
                    ProgramDragKind::Entry { entry, category_id } => {
                        let Some(target) = drop_target_at(x, y, category_id, entry)
                            .or_else(|| last_entry_target.get_value())
                        else {
                            restore_snapshot();
                            return;
                        };
                        if target.new_round {
                            finish_preview();
                            create_round_with_entry(
                                items,
                                rounds,
                                category_id,
                                entry,
                                save_category,
                                save_error,
                                reload,
                            );
                            return;
                        }
                        items.update(|items| {
                            apply_drop(
                                items,
                                &rounds.get_untracked(),
                                category_id,
                                entry,
                                target.round_id,
                                target.index,
                            );
                        });
                        finish_preview();
                        save_category.run(category_id);
                        rounds.update(|rounds| {
                            drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                        });
                    }
                }
            },
            move |current| {
                bump_reorder_generation();
                if let Some((old_items, old_rounds)) = drag_snapshot.get_value() {
                    items.set(old_items);
                    rounds.set(old_rounds);
                }
                let category_id = current.payload.category_id();
                clear_item_shifts(&category_selector(category_id), ENTRY_ATTR);
                clear_item_shifts(&category_selector(category_id), ROUND_ATTR);
                drag_snapshot.set_value(None);
            },
        );
    }

    let on_move_round = Callback::new(move |(round_id, delta): (uuid::Uuid, i32)| {
        let mut category_id = None;
        let mut moved = false;
        let previous = rounds
            .get_untracked()
            .iter()
            .find(|round| round.id == round_id)
            .map(|round| item_tops(&category_selector(round.category_id), ROUND_ATTR))
            .unwrap_or_default();
        rounds.update(|rounds| {
            let Some(round) = rounds.iter().find(|round| round.id == round_id) else {
                return;
            };
            category_id = round.category_id;
            let Some(index) = category_round_ids(rounds, category_id)
                .iter()
                .position(|id| *id == round_id)
            else {
                return;
            };
            let target = index as i32 + delta;
            if target < 0 || target as usize >= category_round_ids(rounds, category_id).len() {
                return;
            }
            move_round_to(rounds, round_id, target as usize);
            moved = true;
        });
        if moved {
            animate_reorder(previous, None, ROUND_ATTR);
            save_category.run(category_id);
        }
    });
    let on_move_entry = Callback::new(move |(entry, delta): (ProgramEntryRef, i32)| {
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        let previous = item_tops(&category_selector(category_id), ENTRY_ATTR);
        let mut moved = false;
        items.update(|items| {
            moved = move_entry_by(items, &rounds.get_untracked(), entry, delta);
        });
        if moved {
            rounds.update(|rounds| {
                drop_empty_rounds(&items.get_untracked(), rounds, category_id);
            });
            animate_reorder(previous, None, ENTRY_ATTR);
            save_category.run(category_id);
        }
    });
    let placing = RwSignal::new(None::<ProgramEntryRef>);
    let on_place_entry = Callback::new(move |(entry, target): (ProgramEntryRef, PlaceTarget)| {
        placing.set(None);
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        match target {
            PlaceTarget::NewRound => {
                create_round_with_entry(
                    items,
                    rounds,
                    category_id,
                    entry,
                    save_category,
                    save_error,
                    reload,
                );
            }
            PlaceTarget::NoRound | PlaceTarget::Round(_) => {
                let round_id = match target {
                    PlaceTarget::Round(round_id) => Some(round_id),
                    _ => None,
                };
                let previous = item_tops(&category_selector(category_id), ENTRY_ATTR);
                let mut moved = false;
                items.update(|items| {
                    moved = place_entry(items, &rounds.get_untracked(), entry, round_id);
                });
                if moved {
                    rounds.update(|rounds| {
                        drop_empty_rounds(&items.get_untracked(), rounds, category_id);
                    });
                    animate_reorder(previous, None, ENTRY_ATTR);
                    save_category.run(category_id);
                }
            }
        }
    });
    let on_open_place = Callback::new(move |entry: ProgramEntryRef| {
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        let unassigned = items
            .get_untracked()
            .iter()
            .any(|item| item_matches_entry(item, entry) && item.round_id.is_none());
        let has_rounds = rounds
            .get_untracked()
            .iter()
            .any(|round| round.category_id == category_id);
        if unassigned && !has_rounds {
            on_place_entry.run((entry, PlaceTarget::NewRound));
        } else {
            placing.set(Some(entry));
        }
    });
    provide_context(ProgramEntryActions {
        move_entry: on_move_entry,
        open_place: on_open_place,
        place_entry: on_place_entry,
    });
    provide_context(placing);

    let mut groups: Vec<(Option<crate::models::SongCategory>, String)> = categories
        .into_iter()
        .map(|category| (Some(category.clone()), category.name))
        .collect();
    groups.push((None, tr!("wishlist-uncategorized")));

    view! {
        <Show when=move || save_error.get().is_some()>
            <p class="form-error" role="alert">{move || save_error.get().unwrap_or_default()}</p>
        </Show>
        <section class="card wishlist-listing">
            <Show when=move || items.get().is_empty()>
                <p class="wishlist-empty" data-testid="program-empty">{move || tr!("program-empty")}</p>
            </Show>
            <super::entry::ProgramPlaceDialog items rounds/>
            <div
                class="wishlist-category-groups"
                class:is-pointer-dragging=move || drag.get().is_some_and(|drag| drag.dragging)
            >
                {groups
                    .into_iter()
                    .map(|(category, name)| {
                        let category_id = category.map(|category| category.id);
                        view! {
                            <ProgramCategory
                                category_id
                                name
                                items
                                rounds
                                on_move_round
                                reload
                            />
                        }
                    })
                    .collect_view()}
            </div>
        </section>
    }
}

#[component]
fn ProgramCategory(
    category_id: Option<uuid::Uuid>,
    name: String,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    reload: Callback<()>,
) -> impl IntoView {
    let entries = Memo::new(move |_| category_entries(&items.get(), category_id));
    let category_rounds = Memo::new(move |_| {
        let mut list: Vec<ProgramRound> = rounds
            .get()
            .into_iter()
            .filter(|round| round.category_id == category_id)
            .collect();
        list.sort_by_key(|round| round.position);
        list
    });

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
                each=move || category_rounds.get()
                key=|round| round.id
                children=move |round| {
                    view! {
                        <ProgramRoundSection
                            category_id
                            round_id=Some(round.id)
                            items
                            rounds
                            on_move_round
                            on_layout_changed=reload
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
                on_layout_changed=reload
            />
        </section>
    }
}

/// Read-only song or medley card, using the same layout as the wishlist.
#[component]
pub(super) fn ProgramEntryView(entry: ProgramEntryRef, songs: Vec<WishlistItem>) -> impl IntoView {
    match entry {
        ProgramEntryRef::Song(_) => {
            let song = songs.into_iter().next().unwrap_or_else(|| unreachable!());
            view! {
                <div class="wishlist-item-line">
                    <SongCardBody item=song/>
                </div>
            }
            .into_any()
        }
        ProgramEntryRef::Medley(_) => {
            let songs = RwSignal::new(songs);
            view! { <MedleyCardInner songs=songs.into()/> }.into_any()
        }
    }
}
