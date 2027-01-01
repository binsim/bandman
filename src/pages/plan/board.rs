use super::{
    add_dialog::PlanAddDialog,
    api::{plan_dispose_item, plan_list},
    drag::{
        PlanDrag, PlanTarget, apply_local_move, create_move_queue, persist_move, reload_when_idle,
        request_remove,
    },
    entry::{PlanEntryActions, PlanEntryCard, entry_title, section_entries},
};
use crate::{
    components::{
        confirm_dialog::ConfirmDeleteDialog,
        drag_drop::{DragDropArea, Draggable, Drop, Droppable, use_active_drag},
        icons::{PlusIcon, TrashIcon},
    },
    models::{PlanData, PlanEntry, PlanSection, ProgramEntryRef, WishlistItem},
    pages::wishlist::add_dialog::WishlistAddDialog,
};

use leptos::portal::Portal;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub fn PlanPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<crate::models::Member>>>();
    let plan = Resource::new(|| (), |_| async move { plan_list().await });
    view! {
        <div class="plan-page">
            <Suspense fallback=|| view! {
                <section>
                    <h1>{move || tr!("nav-plan")}</h1>
                    <p class="muted">{move || tr!("plan-loading")}</p>
                </section>
            }>
                {move || match member.get().flatten() {
                    Some(_) => match plan.get() {
                        Some(Ok(data)) => view! { <PlanLoaded initial=data plan/> }.into_any(),
                        Some(Err(error)) => view! {
                            <section>
                                <h1>{tr!("nav-plan")}</h1>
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
fn PlanLoaded(initial: PlanData, plan: Resource<Result<PlanData, ServerFnError>>) -> impl IntoView {
    let entries = RwSignal::new(initial.entries);
    let catalog = RwSignal::new(initial.catalog);
    let loaded_once = StoredValue::new(false);
    Effect::new(move |_| {
        if let Some(Ok(data)) = plan.get() {
            if loaded_once.get_value() {
                entries.set(data.entries);
                catalog.set(data.catalog);
            }
            loaded_once.set_value(true);
        }
    });
    let reload = Callback::new(move |_: ()| plan.refetch());
    view! {
        <section class="plan-header">
            <h1>{move || tr!("nav-plan")}</h1>
            <p class="muted">{move || tr!("plan-lead")}</p>
        </section>
        <PlanBoard entries catalog reload/>
    }
}

#[component]
fn PlanBoard(
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    reload: Callback<()>,
) -> impl IntoView {
    let save_error = RwSignal::new(Option::<String>::None);
    let adding = RwSignal::new(Option::<PlanSection>::None);
    let placing = RwSignal::new(Option::<uuid::Uuid>::None);
    let leaving = RwSignal::new(Option::<uuid::Uuid>::None);
    let snapshot_entries = StoredValue::new(None::<Vec<PlanEntry>>);

    let move_queue = create_move_queue(entries, save_error, reload);
    let reload = Callback::new(move |_| reload_when_idle(move_queue));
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
            persist_move(move_queue, entry_id, section, target as usize);
        }),
        open_place: Callback::new(move |entry_id| placing.set(Some(entry_id))),
        leave: Callback::new(move |entry_id| leaving.set(Some(entry_id))),
        remove: Callback::new(move |entry_id| {
            request_remove(entry_id, entries, catalog, leaving, save_error, reload);
        }),
    });

    view! {
        <Show when=move || save_error.get().is_some()>
            <p class="form-error" role="alert">{move || save_error.get().unwrap_or_default()}</p>
        </Show>
        <DragDropArea
            snapshot=move |_| {
                snapshot_entries.set_value(Some(entries.get_untracked()));
            }
            restore=move |_| {
                if let Some(previous) = snapshot_entries.get_value() {
                    entries.set(previous);
                }
            }
            on_preview=Callback::new(move |drop: Drop<PlanDrag>| {
                match drop.target {
                    PlanTarget::Remove => {
                        if let Some(previous) = snapshot_entries.get_value() {
                            entries.set(previous);
                        }
                    }
                    PlanTarget::Section(section) => {
                        entries.update(|entries| {
                            apply_local_move(entries, drop.item.0, section, drop.index);
                        });
                    }
                }
            })
            on_drop=Callback::new(move |drop: Drop<PlanDrag>| {
                match drop.target {
                    PlanTarget::Remove => {
                        if let Some(previous) = snapshot_entries.get_value() {
                            entries.set(previous);
                        }
                        snapshot_entries.set_value(None);
                        request_remove(drop.item.0, entries, catalog, leaving, save_error, reload);
                    }
                    PlanTarget::Section(section) => {
                        snapshot_entries.set_value(None);
                        persist_move(move_queue, drop.item.0, section, drop.index);
                    }
                }
            })
        >
            <div class="plan-board">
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
                <PlanRemoveDrop/>
            </div>
        </DragDropArea>
        <PlanAddDialog section=adding entries catalog reload/>
        <PlanLeaveHost leaving entries catalog reload/>
        <PlanPlaceDialog placing entries persist=Callback::new(move |(entry_id, section)| {
            let index = section_entries(&entries.get_untracked(), section).len();
            persist_move(move_queue, entry_id, section, index);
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
        <Droppable target=PlanTarget::Section(section)>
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
                    aria-label=move || tr!("plan-add-to", { "section" => section_title(section) })
                    title=move || tr!("plan-add-to", { "section" => section_title(section) })
                    data-testid="plan-add"
                    on:click=move |_| adding.set(Some(section))
                >
                    <PlusIcon />
                </button>
            </header>
            <div class="plan-section-entries" data-drop-list="">
                <Show when=move || items.get().is_empty()>
                    <p class="muted" data-testid="plan-section-empty">{move || tr!("plan-section-empty")}</p>
                </Show>
                <For
                    each=move || items.get()
                    key=|entry| entry.id
                    children=move |entry| {
                        let entry_id = entry.id;
                        view! {
                            <Draggable item=PlanDrag(entry_id)>
                                <PlanEntryCard entry entries catalog save_error reload/>
                            </Draggable>
                        }
                    }
                />
            </div>
        </section>
        </Droppable>
    }
}

#[component]
fn PlanRemoveDrop() -> impl IntoView {
    let visible = move || use_active_drag::<PlanDrag>().is_some();
    let approaching = RwSignal::new(false);
    Effect::new(move |_| {
        if !visible() {
            approaching.set(false);
        }
    });
    let approach_listener = window_event_listener(leptos::ev::pointermove, move |event| {
        let near = pointer_near_bottom(event.client_y());
        if approaching.get_untracked() != near {
            approaching.set(near);
        }
    });
    on_cleanup(move || approach_listener.remove());
    view! {
        <Portal>
            <Droppable target=PlanTarget::Remove exact=true>
                <div
                    class="plan-remove-drop"
                    class:is-visible=visible
                    class:is-approaching=move || approaching.get()
                    data-drop-shrink=""
                    data-testid="plan-remove-drop"
                    title=move || tr!("plan-entry-remove-drop")
                    aria-label=move || tr!("plan-entry-remove")
                >
                    <TrashIcon />
                    <span>{move || tr!("plan-entry-remove-drop")}</span>
                </div>
            </Droppable>
        </Portal>
    }
}

fn pointer_near_bottom(y: i32) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(window) = web_sys::window() else {
            return false;
        };
        let dragging = window
            .document()
            .and_then(|document| document.body())
            .is_some_and(|body| body.class_list().contains("is-pointer-dragging"));
        dragging
            && window
                .inner_height()
                .ok()
                .and_then(|height| height.as_f64())
                .is_some_and(|height| f64::from(y) > height - 180.0)
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = y;
        false
    }
}

#[component]
fn PlanPlaceDialog(
    placing: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    persist: Callback<(uuid::Uuid, PlanSection)>,
) -> impl IntoView {
    let close = Callback::new(move |_: ()| placing.set(None));
    let options_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if placing.get().is_some()
            && let Some(options) = options_ref.get()
        {
            focus_first_button(&options);
        }
    });
    view! {
        <WishlistAddDialog
            open=Signal::derive(move || placing.get().is_some())
            on_close=close
            title=tr!("plan-entry-place-title")
            test_id="plan-place-dialog"
            close_test_id="plan-place-close"
        >
            <div class="board-place-options" node_ref=options_ref>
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
        </WishlistAddDialog>
    }
}

#[cfg(feature = "hydrate")]
fn focus_first_button(container: &web_sys::HtmlElement) {
    use wasm_bindgen::JsCast;
    if let Ok(Some(button)) = container.query_selector("button")
        && let Ok(button) = button.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = button.focus();
    }
}

#[cfg(not(feature = "hydrate"))]
fn focus_first_button<T>(_container: &T) {}

fn section_title(section: PlanSection) -> String {
    match section {
        PlanSection::Preparing => tr!("plan-section-preparing").to_string(),
        PlanSection::Next => tr!("plan-section-next").to_string(),
        PlanSection::Repeat => tr!("plan-section-repeat").to_string(),
    }
}

/// Leave dialog for a plan-only song, used by the board and the detail page.
#[component]
pub(crate) fn PlanOnlySongDelete(
    item_id: uuid::Uuid,
    open: RwSignal<bool>,
    name: Signal<String>,
    on_cancel: Callback<()>,
    on_done: Callback<()>,
) -> impl IntoView {
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    view! {
        <ConfirmDeleteDialog
            open
            pending
            title=Signal::derive(move || tr!("plan-song-leave-title").to_string())
            message=Signal::derive(move || tr!("plan-song-leave-confirm", {"name" => name.get()}))
            confirm_label=Signal::derive(move || tr!("plan-song-leave-delete").to_string())
            confirm_test_id="plan-song-leave-delete"
            cancel_test_id="plan-song-leave-cancel"
            error=Signal::derive(move || error.get())
            on_confirm=Callback::new(move |_| {
                dispose_item(item_id, true, pending, error, move || on_done.run(()));
            })
            extra_label=Signal::derive(move || tr!("wishlist-move-to-program").to_string())
            extra_test_id="plan-song-leave-program"
            on_extra=Callback::new(move |_| {
                dispose_item(item_id, false, pending, error, move || on_done.run(()));
            })
            on_cancel
            popup_test_id="plan-song-leave-confirmation"
            dialog_test_id="plan-song-leave-dialog"
        />
    }
}

#[component]
fn PlanLeaveHost(
    leaving: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    reload: Callback<()>,
) -> impl IntoView {
    let song = Memo::new(move |_| {
        let entry_id = leaving.get()?;
        let entry = entries
            .get()
            .into_iter()
            .find(|entry| entry.id == entry_id)?;
        let ProgramEntryRef::Song(song_id) = entry.kind else {
            return None;
        };
        Some((song_id, entry_title(&entry, &catalog.get())))
    });
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        if leaving.get().is_some() {
            open.set(true);
        }
    });
    view! {
        <Show when=move || song.get().is_some()>
            <PlanOnlySongDelete
                item_id=song.get().map(|(song_id, _)| song_id).unwrap_or_default()
                open
                name=Signal::derive(move || {
                    song.get().map(|(_, title)| title).unwrap_or_default()
                })
                on_cancel=Callback::new(move |_| leaving.set(None))
                on_done=Callback::new(move |_| {
                    leaving.set(None);
                    reload.run(());
                })
            />
        </Show>
    }
}

fn dispose_item(
    item_id: uuid::Uuid,
    delete_song: bool,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_done: impl Fn() + 'static,
) {
    if pending.get_untracked() {
        return;
    }
    pending.set(true);
    error.set(None);
    leptos::task::spawn_local(async move {
        match plan_dispose_item(item_id, delete_song).await {
            Ok(()) => on_done(),
            Err(message) => error.set(Some(message.to_string())),
        }
        pending.set(false);
    });
}
