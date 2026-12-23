use super::{
    drag::{
        DropTarget, ProgramDrag, ProgramDragKind, category_key, drop_round_on_no_round,
        drop_target_at, round_key,
    },
    entry::ProgramEntryRow,
    layout::category_entries,
    round_header::ProgramRoundHeader,
};
use crate::models::{ProgramRound, WishlistItem};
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
                                on_dissolve_round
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
