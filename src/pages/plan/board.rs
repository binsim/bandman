use super::{
    add_dialog::PlanAddDialog,
    board_drag::{install_plan_drag, persist_move},
    catalog::catalog_songs,
    dispose::{PlanSongLeaveDialog, dispose_song},
    drag::PlanDrag,
    entry::{PlanEntryActions, PlanEntryCard},
    place_dialog::{PlanPlaceDialog, section_title},
};
use crate::{
    components::icons::{PlusIcon, TrashIcon},
    models::{PlanEntry, PlanSection, WishlistItem},
};

use leptos::portal::Portal;
use leptos::prelude::*;
use leptos_fluent::tr;

fn section_entries(entries: &[PlanEntry], section: PlanSection) -> Vec<PlanEntry> {
    let mut items: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == section)
        .cloned()
        .collect();
    items.sort_by_key(|entry| entry.position);
    items
}

fn reindex_section(entries: &mut [PlanEntry], section: PlanSection) {
    let mut ids: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == section)
        .map(|entry| (entry.position, entry.id))
        .collect();
    ids.sort_by_key(|(position, id)| (*position, *id));
    for (position, (_, id)) in ids.into_iter().enumerate() {
        if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
            entry.position = position as i32;
        }
    }
}

pub(super) fn apply_local_move(
    entries: &mut Vec<PlanEntry>,
    entry_id: uuid::Uuid,
    section: PlanSection,
    index: usize,
) {
    let Some(position) = entries.iter().position(|entry| entry.id == entry_id) else {
        return;
    };
    let from = entries[position].section;
    let mut entry = entries.remove(position);
    entry.section = section;
    let mut target: Vec<_> = entries
        .iter()
        .filter(|item| item.section == section)
        .map(|item| item.id)
        .collect();
    let index = index.min(target.len());
    target.insert(index, entry_id);
    entries.push(entry);
    for item in entries.iter_mut() {
        if item.section == section
            && let Some(position) = target.iter().position(|id| *id == item.id)
        {
            item.position = position as i32;
        }
    }
    if from != section {
        reindex_section(entries, from);
    }
}

#[component]
pub(super) fn PlanBoard(
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    reload: Callback<()>,
) -> impl IntoView {
    let drag = RwSignal::new(Option::<PlanDrag>::None);
    provide_context(drag);
    let save_error = RwSignal::new(Option::<String>::None);
    let adding = RwSignal::new(Option::<PlanSection>::None);
    let placing = RwSignal::new(Option::<uuid::Uuid>::None);
    let leaving = RwSignal::new(Option::<uuid::Uuid>::None);
    let leave_pending = RwSignal::new(false);
    let leave_error = RwSignal::new(Option::<String>::None);

    provide_context(PlanEntryActions {
        move_by: Callback::new(move |(entry_id, delta): (uuid::Uuid, i32)| {
            let current = entries.get_untracked();
            let Some(entry) = current.iter().find(|entry| entry.id == entry_id) else {
                return;
            };
            let section = entry.section;
            let ordered = section_entries(&current, section);
            let Some(index) = ordered.iter().position(|item| item.id == entry_id) else {
                return;
            };
            let target = index as i32 + delta;
            if target < 0 || target as usize >= ordered.len() {
                return;
            }
            persist_move(
                entries,
                save_error,
                reload,
                apply_local_move,
                entry_id,
                section,
                target as usize,
            );
        }),
        open_place: Callback::new(move |entry_id| placing.set(Some(entry_id))),
        leave: Callback::new(move |entry_id| leaving.set(Some(entry_id))),
    });

    install_plan_drag(
        drag,
        entries,
        catalog,
        save_error,
        leaving,
        reload,
        apply_local_move,
    );

    view! {
        <Show when=move || save_error.get().is_some()>
            <p class="form-error" role="alert">{move || save_error.get().unwrap_or_default()}</p>
        </Show>
        <div
            class="plan-board"
            class:is-pointer-dragging=move || drag.get().is_some_and(|drag| drag.dragging)
        >
            {PlanSection::ALL.into_iter().map(|section| {
                view! {
                    <PlanSectionColumn
                        section
                        entries
                        catalog
                        save_error
                        reload
                        adding
                    />
                }
            }).collect_view()}
        </div>
        <PlanRemoveDrop drag/>
        <PlanAddDialog section=adding entries catalog save_error reload/>
        <Show when=move || leaving.get().is_some()>
            <PlanSongLeaveDialog
                name=Signal::derive(move || {
                    let Some(entry_id) = leaving.get() else {
                        return String::new();
                    };
                    entries
                        .get()
                        .into_iter()
                        .find(|entry| entry.id == entry_id)
                        .and_then(|entry| {
                            catalog_songs(entry.kind, &catalog.get())
                                .first()
                                .map(|song| song.title.clone())
                        })
                        .unwrap_or_default()
                })
                pending=leave_pending
                error=leave_error
                on_delete=Callback::new(move |_| {
                    if let Some(entry_id) = leaving.get_untracked() {
                        dispose_song(
                            entry_id,
                            true,
                            leave_pending,
                            leave_error,
                            reload,
                            Callback::new(move |_| leaving.set(None)),
                        );
                    }
                })
                on_program=Callback::new(move |_| {
                    if let Some(entry_id) = leaving.get_untracked() {
                        dispose_song(
                            entry_id,
                            false,
                            leave_pending,
                            leave_error,
                            reload,
                            Callback::new(move |_| leaving.set(None)),
                        );
                    }
                })
                on_cancel=Callback::new(move |_| leaving.set(None))
            />
        </Show>
        <PlanPlaceDialog placing entries persist=Callback::new(move |(entry_id, section)| {
            let index = section_entries(&entries.get_untracked(), section).len();
            persist_move(
                entries,
                save_error,
                reload,
                apply_local_move,
                entry_id,
                section,
                index,
            );
            placing.set(None);
        })/>
    }
}

#[component]
fn PlanSectionColumn(
    section: PlanSection,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
    adding: RwSignal<Option<PlanSection>>,
) -> impl IntoView {
    let items = Memo::new(move |_| section_entries(&entries.get(), section));
    view! {
        <section
            class="plan-section card"
            data-plan-section=section.as_str()
            data-testid="plan-section"
        >
            <header class="plan-section-header">
                <h2>{move || section_title(section)}</h2>
                <button
                    class="btn btn-primary btn-sm plan-add"
                    type="button"
                    aria-label=move || tr!("plan-add")
                    title=move || tr!("plan-add")
                    data-testid="plan-add"
                    on:click=move |_| adding.set(Some(section))
                >
                    <PlusIcon />
                </button>
            </header>
            <div class="plan-section-entries">
                <Show when=move || items.get().is_empty()>
                    <p class="muted" data-testid="plan-section-empty">{move || tr!("plan-section-empty")}</p>
                </Show>
                <For
                    each=move || items.get()
                    key=|entry| (entry.id, entry.note.clone(), entry.kind)
                    children=move |entry| {
                        view! {
                            <PlanEntryCard entry entries catalog save_error reload/>
                        }
                    }
                />
            </div>
        </section>
    }
}

#[component]
fn PlanRemoveDrop(drag: RwSignal<Option<PlanDrag>>) -> impl IntoView {
    let remove_hot = use_context::<RwSignal<bool>>().unwrap_or_else(|| RwSignal::new(false));
    view! {
        <Portal>
            <div
                class="plan-remove-drop"
                class:is-visible=move || drag.get().is_some_and(|drag| drag.dragging)
                class:is-active=move || remove_hot.get()
                data-plan-remove
                data-testid="plan-remove-drop"
                title=move || tr!("plan-entry-remove-drop")
                aria-label=move || tr!("plan-entry-remove")
            >
                <TrashIcon />
            </div>
        </Portal>
    }
}
