use super::{
    drag::{ProgramDrag, ProgramDragKind, entry_key, start_entry_drag},
    layout::{entry_category, entry_round_id, entry_slot, item_matches_entry},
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
                drag.dragging
                    && matches!(drag.payload, ProgramDragKind::Entry { entry, .. } if entry_key(entry) == key)
            })
        }
    };
    let round_id = move || entry_round_id(&items.get(), entry);
    let can_move = move |delta: i32| {
        let items = items.get();
        let rounds = rounds.get();
        let Some((index, round_id)) = entry_slot(&items, &rounds, category_id, entry) else {
            return false;
        };
        if round_id.is_none() {
            return false;
        }
        let neighbour = if delta < 0 {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        neighbour
            .and_then(|next| {
                category_entry_slots(&items, &rounds, category_id)
                    .get(next)
                    .copied()
            })
            .is_some_and(|(_, neighbour_round, _)| neighbour_round == round_id)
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
                        disabled=move || !can_move(-1)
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
                        disabled=move || !can_move(1)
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
        placing
            .get()
            .and_then(|entry| entry_round_id(&items.get(), entry))
    };
    let category_rounds = move || {
        let Some(entry) = placing.get() else {
            return Vec::new();
        };
        let category_id = items
            .get()
            .into_iter()
            .find(|item| item_matches_entry(item, entry))
            .and_then(|item| entry_category(&item));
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
