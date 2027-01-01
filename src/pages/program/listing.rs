use super::api::{program_list, program_save_layout};
use super::drag::{
    ProgramDragKind, ProgramTarget, commit_entry_change, create_round_with_entry,
    dissolve_and_save, preview_drop,
};
use super::{
    layout::{
        category_entries, category_layout, category_round_ids, category_rounds, entry_category_id,
        item_matches_entry, move_entry_by, move_round_to, place_entry,
    },
    round::{ProgramNewRoundDrop, ProgramRoundSection},
};
use crate::components::drag_drop::{DragDropArea, Drop, Droppable, animate_reorder, item_tops};
use crate::models::{ProgramData, ProgramEntryRef, ProgramRound, WishlistItem};
use leptos::prelude::*;
use leptos_fluent::tr;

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

fn queued_category_save(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) -> Callback<Option<uuid::Uuid>> {
    // Saves run one after another, each with the latest layout, so a fast second
    // change cannot be overwritten by the response of an earlier save.
    let save_running = StoredValue::new(false);
    let save_queued = StoredValue::new(Vec::<Option<uuid::Uuid>>::new());
    let save_category = StoredValue::new(None::<Callback<Option<uuid::Uuid>>>);
    save_category.set_value(Some(Callback::new(
        move |category_id: Option<uuid::Uuid>| {
            if save_running.get_value() {
                save_queued.update_value(|queued| {
                    if !queued.contains(&category_id) {
                        queued.push(category_id);
                    }
                });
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
                let next = save_queued.get_value();
                save_queued.set_value(Vec::new());
                if let Some(save) = save_category.get_value() {
                    for category_id in next {
                        save.run(category_id);
                    }
                }
            });
        },
    )));
    Callback::new(move |category_id: Option<uuid::Uuid>| {
        if let Some(save) = save_category.get_value() {
            save.run(category_id);
        }
    })
}

#[component]
fn ProgramListing(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    categories: Vec<crate::models::SongCategory>,
    reload: Callback<()>,
) -> impl IntoView {
    let suppress_round_edit = RwSignal::new(false);
    provide_context(suppress_round_edit);
    let clear_round_edit = window_event_listener(leptos::ev::pointerdown, move |_| {
        suppress_round_edit.set(false);
    });
    on_cleanup(move || clear_round_edit.remove());
    let save_error = RwSignal::new(Option::<String>::None);
    let save_category = queued_category_save(items, rounds, save_error, reload);
    let snapshot = StoredValue::new(None::<(Vec<WishlistItem>, Vec<ProgramRound>)>);

    let on_move_round = Callback::new(move |(round_id, delta): (uuid::Uuid, i32)| {
        let mut category_id = None;
        let mut moved = false;
        let previous = rounds
            .get_untracked()
            .iter()
            .find(|round| round.id == round_id)
            .map(|_| item_tops())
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
            animate_reorder(previous, None);
            save_category.run(category_id);
        }
    });
    let on_dissolve_round = Callback::new(move |round_id: uuid::Uuid| {
        let Some(category_id) = rounds
            .get_untracked()
            .iter()
            .find(|round| round.id == round_id)
            .map(|round| round.category_id)
        else {
            return;
        };
        dissolve_and_save(items, rounds, round_id, category_id, save_category);
    });
    let on_move_entry = Callback::new(move |(entry, delta): (ProgramEntryRef, i32)| {
        let Some(category_id) = entry_category_id(&items.get_untracked(), entry) else {
            return;
        };
        let previous = item_tops();
        let mut moved = false;
        items.update(|items| {
            moved = move_entry_by(items, &rounds.get_untracked(), entry, delta);
        });
        if moved {
            commit_entry_change(items, rounds, category_id, previous, save_category);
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
                    PlaceTarget::NoRound => None,
                    PlaceTarget::NewRound => return,
                };
                let previous = item_tops();
                let mut moved = false;
                items.update(|items| {
                    moved = place_entry(items, &rounds.get_untracked(), entry, round_id);
                });
                if moved {
                    commit_entry_change(items, rounds, category_id, previous, save_category);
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
            <DragDropArea
                snapshot=move |_| {
                    snapshot.set_value(Some((items.get_untracked(), rounds.get_untracked())));
                    suppress_round_edit.set(false);
                }
                restore=move |_| {
                    if let Some((old_items, old_rounds)) = snapshot.get_value() {
                        items.set(old_items);
                        rounds.set(old_rounds);
                    }
                    suppress_round_edit.set(true);
                }
                on_preview=Callback::new(move |drop: Drop<ProgramDragKind>| {
                    if matches!(
                        (drop.item, drop.target),
                        (
                            ProgramDragKind::Round { .. },
                            ProgramTarget::NoRound { .. }
                        ) | (
                            ProgramDragKind::Entry { .. },
                            ProgramTarget::NewRound { .. }
                        )
                    ) {
                        if let Some((old_items, old_rounds)) = snapshot.get_value() {
                            items.set(old_items);
                            rounds.set(old_rounds);
                        }
                    } else {
                        preview_drop(items, rounds, drop.item, drop.target, drop.index);
                    }
                })
                on_drop=Callback::new(move |drop: Drop<ProgramDragKind>| {
                    snapshot.set_value(None);
                    match (drop.item, drop.target) {
                        (
                            ProgramDragKind::Round {
                                round_id,
                                category_id,
                            },
                            ProgramTarget::NoRound { .. },
                        ) => {
                            suppress_round_edit.set(true);
                            dissolve_and_save(items, rounds, round_id, category_id, save_category);
                        }
                        (
                            ProgramDragKind::Round { category_id, .. },
                            ProgramTarget::Category { .. },
                        ) => {
                            suppress_round_edit.set(true);
                            preview_drop(items, rounds, drop.item, drop.target, drop.index);
                            save_category.run(category_id);
                        }
                        (
                            ProgramDragKind::Entry { entry, category_id },
                            ProgramTarget::NewRound { .. },
                        ) => {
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
                        (
                            ProgramDragKind::Entry { category_id, .. },
                            ProgramTarget::Round { .. } | ProgramTarget::NoRound { .. },
                        ) => {
                            preview_drop(items, rounds, drop.item, drop.target, drop.index);
                            rounds.update(|rounds| {
                                super::layout::drop_empty_rounds(
                                    &items.get_untracked(),
                                    rounds,
                                    category_id,
                                );
                            });
                            save_category.run(category_id);
                        }
                        _ => {}
                    }
                })
            >
                <div class="wishlist-category-groups">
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
                                    on_dissolve_round
                                />
                            }
                        })
                        .collect_view()}
                </div>
            </DragDropArea>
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
    on_dissolve_round: Callback<uuid::Uuid>,
) -> impl IntoView {
    let entries = Memo::new(move |_| category_entries(&items.get(), category_id));
    let rounds_in_category = Memo::new(move |_| category_rounds(&rounds.get(), category_id));

    view! {
        <Droppable target=ProgramTarget::Category { category_id }>
        <section
            class="wishlist-category-group"
            data-program-category=super::drag::category_key(category_id)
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
        </Droppable>
    }
}

pub(super) fn program_detail_href(entry: ProgramEntryRef) -> String {
    match entry {
        ProgramEntryRef::Song(id) => format!("/song/{id}?from=program"),
        ProgramEntryRef::Medley(id) => format!("/medley/{id}?from=program"),
    }
}

#[component]
pub fn ProgramPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<crate::models::Member>>>();
    let program = Resource::new(|| (), |_| async move { program_list().await });
    view! {
        <div class="program-page">
            <Suspense fallback=|| view! {
                <section>
                    <h1>{move || tr!("nav-program")}</h1>
                    <p class="muted">{move || tr!("program-loading")}</p>
                </section>
            }>
                {move || match member.get().flatten() {
                    Some(_) => match program.get() {
                        Some(Ok(data)) => view! { <ProgramLoaded initial=data program/> }.into_any(),
                        Some(Err(error)) => view! {
                            <section>
                                <h1>{tr!("nav-program")}</h1>
                                <p class="from-error" role="alert">{error.to_string()}</p>
                            </section>
                        }.into_any(),
                        None => ().into_any(),
                    },
                    None => ().into_any(),
                }}
            </Suspense>
        </div>
    }
}

#[component]
fn ProgramLoaded(
    initial: ProgramData,
    program: Resource<Result<ProgramData, ServerFnError>>,
) -> impl IntoView {
    let items = RwSignal::new(initial.items);
    let rounds = RwSignal::new(initial.rounds);
    let categories = initial.categories;
    // After a reload the signals take over the fresh server data.
    let loaded_once = StoredValue::new(false);
    Effect::new(move |_| {
        if let Some(Ok(data)) = program.get() {
            if loaded_once.get_value() {
                items.set(data.items);
                rounds.set(data.rounds);
            }
            loaded_once.set_value(true);
        }
    });
    let reload = Callback::new(move |_: ()| program.refetch());
    view! {
        <section class="program-header">
            <h1>{move || tr!("nav-program")}</h1>
            <p class="muted">{move || tr!("program-lead")}</p>
        </section>
        <ProgramListing items rounds categories reload/>
    }
}
