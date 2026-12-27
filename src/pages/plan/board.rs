use super::{
    add_dialog::PlanAddDialog,
    api::plan_move_entry,
    catalog::catalog_songs,
    dispose::{PlanSongLeaveDialog, dispose_song},
    drag::{ENTRY_ATTR, PlanDrag},
    entry::{PlanEntryActions, PlanEntryCard},
};
use crate::{
    components::{
        icons::{PlusIcon, TrashIcon},
        layout::PopupModal,
    },
    models::{PlanEntry, PlanSection, WishlistItem},
    pages::list_reorder::{animate_reorder, item_tops},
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

fn apply_local_move(
    entries: &mut Vec<PlanEntry>,
    entry_id: uuid::Uuid,
    section: PlanSection,
    index: usize,
) {
    let Some(position) = entries.iter().position(|entry| entry.id == entry_id) else {
        return;
    };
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
}

#[component]
pub(super) fn PlanBoard(
    entries: RwSignal<Vec<PlanEntry>>,
    wishlist: RwSignal<Vec<WishlistItem>>,
    program: RwSignal<Vec<WishlistItem>>,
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

    let persist_move = move |entry_id: uuid::Uuid, section: PlanSection, index: usize| {
        let previous = item_tops(".plan-board", ENTRY_ATTR);
        entries.update(|entries| apply_local_move(entries, entry_id, section, index));
        animate_reorder(previous, None, ENTRY_ATTR);
        save_error.set(None);
        leptos::task::spawn_local(async move {
            if let Err(error) = plan_move_entry(entry_id, section, index as i32).await {
                save_error.set(Some(error.to_string()));
                reload.run(());
            }
        });
    };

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
            persist_move(entry_id, section, target as usize);
        }),
        open_place: Callback::new(move |entry_id| placing.set(Some(entry_id))),
    });

    #[cfg(feature = "hydrate")]
    {
        use super::{
            api::plan_remove_entry,
            catalog::entry_plan_only,
            drag::{drop_target_at, over_remove_target, preview_dragged_item},
        };
        use crate::pages::drag_session::listen_pointer_drag;
        let snapshot = StoredValue::new(None::<Vec<PlanEntry>>);
        let remove_hot = RwSignal::new(false);
        provide_context(remove_hot);
        let persist_remove = move |entry_id: uuid::Uuid| {
            let plan_only = entries
                .get_untracked()
                .into_iter()
                .find(|entry| entry.id == entry_id)
                .is_some_and(|entry| {
                    entry_plan_only(&entry, &wishlist.get_untracked(), &program.get_untracked())
                });
            if plan_only {
                leaving.set(Some(entry_id));
                return;
            }
            entries.update(|entries| entries.retain(|entry| entry.id != entry_id));
            save_error.set(None);
            leptos::task::spawn_local(async move {
                if let Err(error) = plan_remove_entry(entry_id).await {
                    save_error.set(Some(error.to_string()));
                    reload.run(());
                }
            });
        };
        listen_pointer_drag(
            drag,
            true,
            move |next| {
                if snapshot.get_value().is_none() {
                    snapshot.set_value(Some(entries.get_untracked()));
                }
                if over_remove_target(next.x, next.y) {
                    remove_hot.set(true);
                    if snapshot
                        .get_value()
                        .is_some_and(|previous| entries.get_untracked() != previous)
                    {
                        restore_drag_preview(entries, snapshot, Some(next.payload));
                    }
                } else {
                    remove_hot.set(false);
                    if let Some((section, index)) = drop_target_at(next.x, next.y, next.payload) {
                        let previous = item_tops(".plan-board", ENTRY_ATTR);
                        let before = entries.get_untracked();
                        entries.update(|entries| {
                            apply_local_move(entries, next.payload, section, index)
                        });
                        if entries.get_untracked() != before {
                            animate_reorder(previous, Some(&next.payload.to_string()), ENTRY_ATTR);
                        }
                    } else if snapshot
                        .get_value()
                        .is_some_and(|previous| entries.get_untracked() != previous)
                    {
                        restore_drag_preview(entries, snapshot, Some(next.payload));
                    }
                }
                preview_dragged_item(next);
            },
            move |current, x, y| {
                if !current.dragging {
                    snapshot.set_value(None);
                    remove_hot.set(false);
                    return;
                }
                if remove_hot.get_untracked() || over_remove_target(x, y) {
                    restore_drag_preview(entries, snapshot, None);
                    persist_remove(current.payload);
                } else if let Some((section, index)) = drop_target_at(x, y, current.payload) {
                    persist_move(current.payload, section, index);
                } else {
                    restore_drag_preview(entries, snapshot, None);
                }
                snapshot.set_value(None);
                remove_hot.set(false);
            },
            move |_| {
                restore_drag_preview(entries, snapshot, None);
                snapshot.set_value(None);
                remove_hot.set(false);
            },
        );
    }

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
                        wishlist
                        program
                        save_error
                        reload
                        adding
                    />

                }
            }).collect_view()}
        </div>
        <PlanRemoveDrop drag/>
        <PlanAddDialog section=adding entries wishlist program save_error reload/>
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
                            catalog_songs(entry.kind, &wishlist.get(), &program.get())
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
            persist_move(entry_id, section, index);
            placing.set(None);
        })/>
    }
}

#[component]
fn PlanSectionColumn(
    section: PlanSection,
    entries: RwSignal<Vec<PlanEntry>>,
    wishlist: RwSignal<Vec<WishlistItem>>,
    program: RwSignal<Vec<WishlistItem>>,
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
                            <PlanEntryCard entry entries wishlist program save_error reload/>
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

#[cfg(feature = "hydrate")]
fn restore_drag_preview(
    entries: RwSignal<Vec<PlanEntry>>,
    snapshot: StoredValue<Option<Vec<PlanEntry>>>,
    dragging: Option<uuid::Uuid>,
) {
    let Some(previous_entries) = snapshot.get_value() else {
        return;
    };
    let previous = item_tops(".plan-board", ENTRY_ATTR);
    if entries.get_untracked() != previous_entries {
        entries.set(previous_entries);
    }
    let dragging = dragging.map(|entry_id| entry_id.to_string());
    animate_reorder(previous, dragging.as_deref(), ENTRY_ATTR);
}

fn section_title(section: PlanSection) -> String {
    match section {
        PlanSection::Preparing => tr!("plan-section-preparing").to_string(),
        PlanSection::Next => tr!("plan-section-next").to_string(),
        PlanSection::Repeat => tr!("plan-section-repeat").to_string(),
    }
}

#[component]
fn PlanPlaceDialog(
    placing: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    persist: Callback<(uuid::Uuid, PlanSection)>,
) -> impl IntoView {
    let close = move |_| placing.set(None);
    view! {
        <Show when=move || placing.get().is_some()>
            <button class="plan-dialog-backdrop" type="button" aria-label=move || tr!("wishlist-close-dialog") on:click=close></button>
            <PopupModal data_testid="plan-place-dialog">
                <section class="plan-dialog popup-modal-panel" role="dialog" aria-modal="true">
                    <h2>{move || tr!("plan-entry-place-title")}</h2>
                    <div class="plan-add-options">
                        {move || {
                            let current_section = placing.get().and_then(|entry_id| {
                                entries
                                    .get()
                                    .into_iter()
                                    .find(|entry| entry.id == entry_id)
                                    .map(|entry| entry.section)
                            });
                            PlanSection::ALL
                                .into_iter()
                                .filter(|section| Some(*section) != current_section)
                                .map(|section| {
                                    view! {
                                        <button
                                            class="btn btn-ghost"
                                            type="button"
                                            data-testid="plan-place-section"
                                            on:click=move |_| {
                                                if let Some(entry_id) = placing.get() {
                                                    persist.run((entry_id, section));
                                                }
                                            }
                                        >
                                            {section_title(section)}
                                        </button>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                </section>
            </PopupModal>
        </Show>
    }
}
