use super::{
    api::{program_delete_round, program_rename_round},
    drag::{
        DropTarget, ProgramDrag, ProgramDragKind, category_key, drop_round_on_no_round,
        drop_target_at, round_key, start_round_drag,
    },
    entry::ProgramEntryRow,
    layout::category_entries,
};
use crate::{
    components::{
        icons::{ChevronDownIcon, ChevronUpIcon, TrashIcon},
        inline_edit::EditableField,
    },
    models::{ProgramRound, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

/// One drop area: a named round or the "no round" area of a category.
#[component]
pub(super) fn ProgramRoundSection(
    category_id: Option<uuid::Uuid>,
    round_id: Option<uuid::Uuid>,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    on_layout_changed: Callback<()>,
) -> impl IntoView {
    let drag = expect_context::<RwSignal<Option<ProgramDrag>>>();
    let is_drop_target = move || {
        drag.get().is_some_and(|drag| {
            if !drag.dragging {
                return false;
            }
            match drag.payload {
                ProgramDragKind::Entry {
                    entry,
                    category_id: drag_category,
                } => {
                    drag_category == category_id
                        && drop_target_at(drag.x, drag.y, category_id, entry).is_some_and(
                            |target: DropTarget| !target.new_round && target.round_id == round_id,
                        )
                }
                ProgramDragKind::Round {
                    category_id: drag_category,
                    ..
                } => {
                    round_id.is_none()
                        && drag_category == category_id
                        && drop_round_on_no_round(drag.x, drag.y, category_id)
                }
            }
        })
    };
    let is_dragging = move || {
        drag.get().is_some_and(|drag| {
            drag.dragging
                && matches!(drag.payload, ProgramDragKind::Round { round_id: dragged, .. } if Some(dragged) == round_id)
        })
    };
    // Entries react to drops, which update `items` locally before saving.
    let entries = Memo::new(move |_| {
        category_entries(&items.get(), category_id)
            .into_iter()
            .filter(|(_, songs)| songs[0].round_id == round_id)
            .collect::<Vec<_>>()
    });
    let is_empty = move || entries.get().is_empty();
    // Empty "no round" stays available as a drop target while an entry or round is dragged.
    let show_section = move || {
        round_id.is_some()
            || !is_empty()
            || entry_dragging_in_category(drag, category_id)
            || round_dragging_in_category(drag, category_id)
    };

    view! {
        <Show when=show_section>
            <section
                class="program-round"
                class:is-unassigned=round_id.is_none()
                class:is-pointer-drop-target=is_drop_target
                class:is-pointer-dragging=is_dragging
                data-program-round=round_key(round_id)
                data-program-category=category_key(category_id)
                data-testid="program-round"
            >
                <div class="program-round-body" data-reorder-preview="">
                    {match round_id {
                        Some(round_id) => view! {
                            <ProgramRoundHeader
                                category_id
                                round_id
                                rounds
                                on_move_round
                                on_layout_changed
                            />
                        }.into_any(),
                        None => view! {
                            <h3 class="program-round-title program-unassigned-title">{move || tr!("program-no-round")}</h3>
                        }.into_any(),
                    }}
                    <div class="program-round-entries">
                        <For
                            each=move || entries.get()
                            key=|(entry, songs)| {
                                (
                                    *entry,
                                    songs
                                        .iter()
                                        .map(|song| (song.id, song.title.clone(), song.labels.len()))
                                        .collect::<Vec<_>>(),
                                )
                            }
                            children=move |(entry, songs)| {
                                view! { <ProgramEntryRow entry category_id songs items rounds/> }
                                    .into_any()
                            }
                        />
                        <Show when=is_empty>
                            <p class="program-round-empty">{move || tr!("program-round-empty")}</p>
                        </Show>
                    </div>
                </div>
            </section>
        </Show>
    }
}

fn entry_dragging_in_category(
    drag: RwSignal<Option<ProgramDrag>>,
    category_id: Option<uuid::Uuid>,
) -> bool {
    drag.get().is_some_and(|drag| {
        drag.dragging
            && matches!(drag.payload, ProgramDragKind::Entry { category_id: drag_category, .. } if drag_category == category_id)
    })
}

fn round_dragging_in_category(
    drag: RwSignal<Option<ProgramDrag>>,
    category_id: Option<uuid::Uuid>,
) -> bool {
    drag.get().is_some_and(|drag| {
        drag.dragging
            && matches!(drag.payload, ProgramDragKind::Round { category_id: drag_category, .. } if drag_category == category_id)
    })
}

#[component]
fn ProgramRoundHeader(
    category_id: Option<uuid::Uuid>,
    round_id: uuid::Uuid,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    on_layout_changed: Callback<()>,
) -> impl IntoView {
    let drag = expect_context::<RwSignal<Option<ProgramDrag>>>();
    let suppress_round_edit = expect_context::<RwSignal<bool>>();
    let name = RwSignal::new(
        rounds
            .get_untracked()
            .into_iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name)
            .unwrap_or_default(),
    );
    let round_order = Memo::new(move |_| {
        let rounds = rounds.get();
        let category_id = rounds
            .iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.category_id);
        let mut ordered: Vec<_> = rounds
            .into_iter()
            .filter(|round| round.category_id == category_id)
            .collect();
        ordered.sort_by_key(|round| round.position);
        ordered
    });
    let number = move || {
        round_order
            .get()
            .iter()
            .position(|round| round.id == round_id)
            .unwrap_or(0)
            + 1
    };
    let round_count = move || round_order.get().len();
    let editing = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let save_name = Callback::new(move |_: ()| {
        if pending.get_untracked() {
            return;
        }
        let new_name = name.get_untracked().trim().to_string();
        let stored = rounds
            .get_untracked()
            .iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name.clone())
            .unwrap_or_default();
        editing.set(false);
        if new_name == stored {
            name.set(stored);
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match program_rename_round(round_id, Some(new_name.clone())).await {
                Ok(()) => {
                    let stored = (!new_name.is_empty()).then(|| new_name.clone());
                    rounds.update(|rounds| {
                        if let Some(round) = rounds.iter_mut().find(|round| round.id == round_id) {
                            round.name = stored.clone();
                        }
                    });
                    name.set(new_name);
                }
                Err(message) => {
                    name.set(stored);
                    error.set(Some(message.to_string()));
                }
            }
            pending.set(false);
        });
    });
    let cancel_name = Callback::new(move |_: ()| {
        let stored = rounds
            .get_untracked()
            .into_iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name)
            .unwrap_or_default();
        name.set(stored);
        editing.set(false);
    });
    let delete = move |_| {
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match program_delete_round(round_id).await {
                Ok(()) => on_layout_changed.run(()),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <header
            class="program-round-header"
            aria-label=move || tr!("program-round-drag")
            on:pointerdown=move |event| {
                start_round_drag(drag, suppress_round_edit, round_id, category_id, &event)
            }
        >
            <EditableField
                editing
                pending=pending.into()
                can_edit=Signal::derive(move || !suppress_round_edit.get())
                on_save=save_name
                on_cancel=cancel_name
                view=ViewFn::from(move || {
                    let current = rounds
                        .get()
                        .into_iter()
                        .find(|round| round.id == round_id)
                        .and_then(|round| round.name);
                    view! {
                        <h3 class="program-round-title" data-testid="program-round-title">
                            {match current {
                                Some(name) => tr!("program-round-named", {"number" => number(), "name" => name}),
                                None => tr!("program-round", {"number" => number()}),
                            }}
                        </h3>
                    }
                })
            >
                <input
                    class="input"
                    maxlength="60"
                    aria-label=move || tr!("program-round-name")
                    placeholder=move || tr!("program-round-name")
                    prop:value=move || name.get()
                    on:input=move |event| name.set(event_target_value(&event))
                    data-testid="program-round-name-input"
                />
            </EditableField>
            <div class="program-round-actions">
                <button
                    class="btn btn-ghost btn-sm program-round-move"
                    type="button"
                    aria-label=move || tr!("program-round-up")
                    title=move || tr!("program-round-up")
                    disabled=move || number() <= 1 || pending.get()
                    on:click=move |_| on_move_round.run((round_id, -1))
                    data-testid="program-round-up"
                >
                    <ChevronUpIcon />
                </button>
                <button
                    class="btn btn-ghost btn-sm program-round-move"
                    type="button"
                    aria-label=move || tr!("program-round-down")
                    title=move || tr!("program-round-down")
                    disabled=Signal::derive(move || number() >= round_count() || pending.get())
                    on:click=move |_| on_move_round.run((round_id, 1))
                    data-testid="program-round-down"
                >
                    <ChevronDownIcon />
                </button>
                <button
                    class="btn btn-ghost btn-danger btn-sm program-round-delete"
                    type="button"
                    aria-label=move || tr!("program-round-delete")
                    title=move || tr!("program-round-delete")
                    disabled=move || pending.get()
                    on:click=delete
                    data-testid="program-round-delete"
                >
                    <TrashIcon />
                </button>
            </div>
        </header>
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
    }
}

/// Drop area that creates a new round for the dragged entry.
#[component]
pub(super) fn ProgramNewRoundDrop(category_id: Option<uuid::Uuid>) -> impl IntoView {
    let drag = expect_context::<RwSignal<Option<ProgramDrag>>>();
    let is_drop_target = move || {
        drag.get().is_some_and(|drag| {
            drag.dragging
                && matches!(
                    drag.payload,
                    ProgramDragKind::Entry { entry, category_id: drag_category }
                        if drag_category == category_id
                            && drop_target_at(drag.x, drag.y, category_id, entry)
                                .is_some_and(|target: DropTarget| target.new_round)
                )
        })
    };
    view! {
        <Show when=move || entry_dragging_in_category(drag, category_id)>
            <div
                class="program-new-round"
                class:is-pointer-drop-target=is_drop_target
                data-program-new-round="true"
                data-program-category=category_key(category_id)
                data-testid="program-new-round-drop"
            >
                {move || tr!("program-new-round-drop")}
            </div>
        </Show>
    }
}
