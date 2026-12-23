use super::{
    drag::{ProgramDrag, entry_key, start_entry_drag},
    listing::{PlaceTarget, ProgramEntryActions, ProgramEntryView, category_entry_slots},
};
use crate::{
    components::{
        icons::{ChevronDownIcon, ChevronUpIcon, MoveIcon, PlusIcon},
        layout::PopupModal,
    },
    models::{ProgramEntryRef, ProgramRound, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

/// A program entry: one song or a medley, with mobile buttons for order and placement.
#[component]
pub(super) fn ProgramEntryRow(
    entry: ProgramEntryRef,
    category_id: Option<uuid::Uuid>,
    songs: Vec<WishlistItem>,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
) -> AnyView {
    let drag = expect_context::<RwSignal<Option<ProgramDrag>>>();
    let actions = expect_context::<ProgramEntryActions>();
    let key = entry_key(entry);
    let is_medley = matches!(entry, ProgramEntryRef::Medley(_));
    let is_dragging = {
        let key = key.clone();
        move || {
            drag.get().is_some_and(|drag| {
                matches!(drag, ProgramDrag::Entry(drag) if drag.dragging && entry_key(drag.entry) == key)
            })
        }
    };
    let round_id = move || {
        items.get().into_iter().find_map(|item| {
            let matches = match entry {
                ProgramEntryRef::Song(id) => item.id == id,
                ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
            };
            matches.then_some(item.round_id)
        })
    };
    let slots = move || category_entry_slots(&items.get(), &rounds.get(), category_id);
    let can_move_up = move || {
        let slots = slots();
        slots
            .iter()
            .position(|(current, _, _)| *current == entry)
            .is_some_and(|index| {
                index > 0 && slots[index - 1].1 == slots[index].1 && slots[index].1.is_some()
            })
    };
    let can_move_down = move || {
        let slots = slots();
        slots
            .iter()
            .position(|(current, _, _)| *current == entry)
            .is_some_and(|index| {
                slots
                    .get(index + 1)
                    .is_some_and(|(_, round_id, _)| *round_id == slots[index].1)
                    && slots[index].1.is_some()
            })
    };

    view! {
        <div
            class="program-entry"
            class:wishlist-item=!is_medley
            class:wishlist-medley=is_medley
            class:is-pointer-draggable=true
            class:is-pointer-dragging=is_dragging
            data-program-entry=key
            data-testid="program-entry"
            on:pointerdown=move |event| {
                event.stop_propagation();
                start_entry_drag(drag, entry, category_id, &event)
            }
            on:dragstart=move |event: leptos::ev::DragEvent| event.prevent_default()
        >
            <ProgramEntryView entry songs/>
            <div class="program-entry-actions">
                <Show
                    when=move || round_id().flatten().is_some()
                    fallback=move || {
                        view! {
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                aria-label=move || tr!("program-entry-add")
                                title=move || tr!("program-entry-add")
                                on:click=move |_| actions.open_place.run(entry)
                                data-testid="program-entry-plus"
                            >
                                <PlusIcon />
                            </button>
                        }
                    }
                >
                    <button
                        class="btn btn-ghost btn-sm"
                        type="button"
                        aria-label=move || tr!("program-entry-up")
                        title=move || tr!("program-entry-up")
                        disabled=move || !can_move_up()
                        on:click=move |_| actions.move_entry.run((entry, -1))
                        data-testid="program-entry-up"
                    >
                        <ChevronUpIcon />
                    </button>
                    <button
                        class="btn btn-ghost btn-sm"
                        type="button"
                        aria-label=move || tr!("program-entry-down")
                        title=move || tr!("program-entry-down")
                        disabled=move || !can_move_down()
                        on:click=move |_| actions.move_entry.run((entry, 1))
                        data-testid="program-entry-down"
                    >
                        <ChevronDownIcon />
                    </button>
                    <button
                        class="btn btn-ghost btn-sm"
                        type="button"
                        aria-label=move || tr!("program-entry-move")
                        title=move || tr!("program-entry-move")
                        on:click=move |_| actions.open_place.run(entry)
                        data-testid="program-entry-move"
                    >
                        <MoveIcon />
                    </button>
                </Show>
            </div>
        </div>
    }
    .into_any()
}

/// Destination list for placing a song into a round, a new round, or no round.
#[component]
pub(super) fn ProgramPlaceDialog(
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
) -> impl IntoView {
    let placing = expect_context::<RwSignal<Option<ProgramEntryRef>>>();
    let actions = expect_context::<ProgramEntryActions>();
    let close = move |_| placing.set(None);
    let escape_listener = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            placing.set(None);
        }
    });
    on_cleanup(move || escape_listener.remove());

    let current_round = move || {
        placing.get().and_then(|entry| {
            items.get().into_iter().find_map(|item| {
                let matches = match entry {
                    ProgramEntryRef::Song(id) => item.id == id,
                    ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
                };
                matches.then_some(item.round_id)
            })
        })
    };
    let category_rounds = move || {
        let Some(entry) = placing.get() else {
            return Vec::new();
        };
        let category_id = items
            .get()
            .into_iter()
            .find_map(|item| {
                let matches = match entry {
                    ProgramEntryRef::Song(id) => item.id == id,
                    ProgramEntryRef::Medley(id) => item.medley_id == Some(id),
                };
                matches.then(|| {
                    if item.medley_id.is_some() {
                        item.medley_category.as_ref().map(|category| category.id)
                    } else {
                        item.song_category.as_ref().map(|category| category.id)
                    }
                })
            })
            .flatten();
        let mut list: Vec<ProgramRound> = rounds
            .get()
            .into_iter()
            .filter(|round| round.category_id == category_id)
            .collect();
        list.sort_by_key(|round| round.position);
        list
    };

    view! {
        <Show when=move || placing.get().is_some()>
            <button
                class="program-place-backdrop"
                type="button"
                aria-label=move || tr!("wishlist-close-dialog")
                on:click=close
            ></button>
            <PopupModal data_testid="program-place-dialog">
                <section
                    class="program-place-dialog popup-modal-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("program-entry-place-title")
                >
                    <header class="program-place-dialog-header">
                        <h2>{move || tr!("program-entry-place-title")}</h2>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-label=move || tr!("wishlist-close-dialog")
                            on:click=close
                            data-testid="program-place-close"
                        >
                            "×"
                        </button>
                    </header>
                    <div class="program-place-options">
                        <Show when=move || current_round().flatten().is_some()>
                            <button
                                class="btn btn-ghost"
                                type="button"
                                on:click=move |_| {
                                    if let Some(entry) = placing.get() {
                                        actions.place_entry.run((entry, PlaceTarget::NoRound));
                                    }
                                }
                                data-testid="program-place-no-round"
                            >
                                {move || tr!("program-no-round")}
                            </button>
                        </Show>
                        <For
                            each=category_rounds
                            key=|round| round.id
                            children=move |round| {
                                let round_id = round.id;
                                let number = round.position + 1;
                                view! {
                                    <Show when=move || current_round().flatten() != Some(round_id)>
                                        <button
                                            class="btn btn-ghost"
                                            type="button"
                                            on:click=move |_| {
                                                if let Some(entry) = placing.get() {
                                                    actions.place_entry.run((entry, PlaceTarget::Round(round_id)));
                                                }
                                            }
                                            data-testid="program-place-round"
                                        >
                                            {match round.name.clone() {
                                                Some(name) => tr!("program-round-named", {"number" => number, "name" => name}),
                                                None => tr!("program-round", {"number" => number}),
                                            }}
                                        </button>
                                    </Show>
                                }
                            }
                        />
                        <button
                            class="btn btn-ghost"
                            type="button"
                            on:click=move |_| {
                                if let Some(entry) = placing.get() {
                                    actions.place_entry.run((entry, PlaceTarget::NewRound));
                                }
                            }
                            data-testid="program-place-new-round"
                        >
                            {move || tr!("program-category-new-round")}
                        </button>
                    </div>
                </section>
            </PopupModal>
        </Show>
    }
}
