use super::{
    api::program_rename_round,
    drag::{ProgramDragKind, ProgramTarget, category_key, round_key},
    entry::ProgramEntryRow,
    layout::{category_entries, category_rounds},
};
use crate::{
    components::{
        drag_drop::{Draggable, Droppable, use_active_drag},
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
    on_dissolve_round: Callback<uuid::Uuid>,
) -> impl IntoView {
    let entries = Memo::new(move |_| {
        category_entries(&items.get(), category_id)
            .into_iter()
            .filter(|(_, songs)| songs[0].round_id == round_id)
            .collect::<Vec<_>>()
    });
    let is_empty = move || entries.get().is_empty();
    let show_section =
        move || round_id.is_some() || !is_empty() || dragging_in_category(category_id);

    view! {
        <Show when=show_section>
            {move || match round_id {
                Some(round_id) => view! {
                    <Draggable item=ProgramDragKind::Round { round_id, category_id } handle=true>
                        <Droppable target=ProgramTarget::Round { round_id, category_id }>
                            <ProgramRoundBody
                                category_id
                                round_id=Some(round_id)
                                items
                                rounds
                                entries
                                on_move_round
                                on_dissolve_round
                            />
                        </Droppable>
                    </Draggable>
                }.into_any(),
                None => view! {
                    <Droppable target=ProgramTarget::NoRound { category_id }>
                        <ProgramRoundBody
                            category_id
                            round_id=None
                            items
                            rounds
                            entries
                            on_move_round
                            on_dissolve_round
                        />
                    </Droppable>
                }.into_any(),
            }}
        </Show>
    }
}

fn dragging_in_category(category_id: Option<uuid::Uuid>) -> bool {
    match use_active_drag::<ProgramDragKind>() {
        Some(ProgramDragKind::Entry {
            category_id: drag_category,
            ..
        })
        | Some(ProgramDragKind::Round {
            category_id: drag_category,
            ..
        }) => drag_category == category_id,
        None => false,
    }
}

#[component]
fn ProgramRoundBody(
    category_id: Option<uuid::Uuid>,
    round_id: Option<uuid::Uuid>,
    items: RwSignal<Vec<WishlistItem>>,
    rounds: RwSignal<Vec<ProgramRound>>,
    entries: Memo<Vec<(crate::models::ProgramEntryRef, Vec<WishlistItem>)>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    on_dissolve_round: Callback<uuid::Uuid>,
) -> impl IntoView {
    let is_empty = move || entries.get().is_empty();
    view! {
        <section
            class="program-round"
            class:is-unassigned=round_id.is_none()
            data-program-round=round_key(round_id)
            data-program-category=category_key(category_id)
            data-testid="program-round"
        >
            <div class="program-round-body">
                {match round_id {
                    Some(round_id) => view! {
                        <ProgramRoundHeader
                            category_id
                            round_id
                            rounds
                            on_move_round
                            on_dissolve_round
                        />
                    }.into_any(),
                    None => view! {
                        <h3 class="program-round-title program-unassigned-title">{move || tr!("program-no-round")}</h3>
                    }.into_any(),
                }}
                <div class="program-round-entries" data-drop-list="">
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
    }
}

/// Drop area that creates a new round for the dragged entry.
#[component]
pub(super) fn ProgramNewRoundDrop(category_id: Option<uuid::Uuid>) -> impl IntoView {
    let show_drop = move || {
        matches!(
            use_active_drag::<ProgramDragKind>(),
            Some(ProgramDragKind::Entry { category_id: drag_category, .. })
                if drag_category == category_id
        )
    };
    view! {
        <Show when=show_drop>
            <Droppable target=ProgramTarget::NewRound { category_id } exact=true>
                <div
                    class="program-new-round"
                    data-program-category=category_key(category_id)
                    data-testid="program-new-round-drop"
                >
                    {move || tr!("program-new-round-drop")}
                </div>
            </Droppable>
        </Show>
    }
}

#[component]
fn ProgramRoundHeader(
    category_id: Option<uuid::Uuid>,
    round_id: uuid::Uuid,
    rounds: RwSignal<Vec<ProgramRound>>,
    on_move_round: Callback<(uuid::Uuid, i32)>,
    on_dissolve_round: Callback<uuid::Uuid>,
) -> impl IntoView {
    let suppress_round_edit = expect_context::<RwSignal<bool>>();
    let name = RwSignal::new(
        rounds
            .get_untracked()
            .into_iter()
            .find(|round| round.id == round_id)
            .and_then(|round| round.name)
            .unwrap_or_default(),
    );
    let round_order = Memo::new(move |_| category_rounds(&rounds.get(), category_id));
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
        on_dissolve_round.run(round_id);
    };

    view! {
        <header
            class="program-round-header"
            aria-label=move || tr!("program-round-drag")
            data-drag-handle=""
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
