use super::{
    api::{plan_finish_entry, plan_set_note},
    drag::{PlanDrag, start_entry_drag},
};
use crate::{
    components::{icons::TrashIcon, order_buttons::OrderButtons},
    models::{PlanEntry, PlanSection, ProgramEntryRef, WishlistItem},
    pages::{drag_session::click_target_is_interactive, wishlist::cards::CatalogEntryCard},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[derive(Clone, Copy)]
pub(super) struct PlanEntryActions {
    pub move_by: Callback<(uuid::Uuid, i32)>,
    pub open_place: Callback<uuid::Uuid>,
    pub leave: Callback<uuid::Uuid>,
    pub remove: Callback<uuid::Uuid>,
}

#[component]
pub(super) fn PlanEntryCard(
    entry: PlanEntry,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) -> impl IntoView {
    let drag = expect_context::<RwSignal<Option<PlanDrag>>>();
    let actions = expect_context::<PlanEntryActions>();
    let entry_id = entry.id;
    let kind = entry.kind;
    let navigate = use_navigate();
    let note = RwSignal::new(entry.note.clone().unwrap_or_default());
    let note_focused = RwSignal::new(false);
    let click_started_on_note = RwSignal::new(false);
    let confirming = RwSignal::new(false);
    let pending = RwSignal::new(false);
    Effect::new(move |_| {
        let stored = entries
            .get()
            .into_iter()
            .find(|item| item.id == entry_id)
            .and_then(|item| item.note)
            .unwrap_or_default();
        if !note_focused.get() {
            note.set(stored);
        }
    });

    let songs = { Memo::new(move |_| catalog_songs(kind, &catalog.get())) };
    let in_program = {
        let entry = entry.clone();
        Memo::new(move |_| entry_in_program(&entry, &catalog.get()))
    };
    let plan_only = {
        let entry = entry.clone();
        Memo::new(move |_| entry_plan_only(&entry, &catalog.get()))
    };
    let can_move_up =
        Memo::new(move |_| section_index(&entries.get(), entry_id).is_some_and(|index| index > 0));
    let can_move_down = Memo::new(move |_| {
        let current = entries.get();
        let Some(entry) = current.iter().find(|item| item.id == entry_id) else {
            return false;
        };
        section_index(&current, entry_id)
            .is_some_and(|index| index + 1 < section_entries(&current, entry.section).len())
    });

    let save_note = move || {
        let value = note.get_untracked();
        let stored = {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };
        let current = entries
            .get_untracked()
            .into_iter()
            .find(|entry| entry.id == entry_id)
            .and_then(|entry| entry.note);
        if stored == current {
            note.set(stored.unwrap_or_default());
            return;
        }
        let sent = stored.clone();
        leptos::task::spawn_local(async move {
            match plan_set_note(entry_id, stored.clone()).await {
                Ok(()) => {
                    entries.update(|entries| {
                        if let Some(entry) = entries.iter_mut().find(|entry| entry.id == entry_id) {
                            entry.note = stored.clone();
                        }
                    });
                    let typed = note.get_untracked();
                    let typed = typed.trim();
                    let unchanged = match &sent {
                        Some(sent) => typed == sent,
                        None => typed.is_empty(),
                    };
                    if unchanged {
                        note.set(sent.unwrap_or_default());
                    }
                }
                Err(error) => {
                    save_error.set(Some(error.to_string()));
                    reload.run(());
                }
            }
        });
    };

    let finish = move || {
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        confirming.set(false);
        leptos::task::spawn_local(async move {
            match plan_finish_entry(entry_id).await {
                Ok(()) => reload.run(()),
                Err(error) => {
                    save_error.set(Some(error.to_string()));
                    reload.run(());
                }
            }
            pending.set(false);
        });
    };

    view! {
        <article
            class="plan-entry"
            class:is-pointer-draggable=true
            class:is-pointer-dragging=move || {
                drag.get().is_some_and(|drag| drag.dragging && drag.payload == entry_id)
            }
            data-plan-entry=entry_id.to_string()
            data-testid="plan-entry"
            on:pointerdown=move |event| {
                click_started_on_note.set(pointer_target_in_note(&event));
                start_entry_drag(drag, entry_id, &event);
            }
            on:dragstart=move |event: leptos::ev::DragEvent| event.prevent_default()
            on:click=move |event: leptos::ev::MouseEvent| {
                if click_target_is_interactive(&event) || click_started_on_note.get_untracked() {
                    click_started_on_note.set(false);
                    return;
                }
                navigate(&detail_href(kind), Default::default());
            }
        >
            <CatalogEntryCard entry=kind songs=songs.into() href=detail_href(kind)/>
            <label
                class="plan-entry-note"
                on:pointerdown=move |event| {
                    click_started_on_note.set(true);
                    event.stop_propagation();
                }
            >
                <span class="sr-only">{move || tr!("plan-entry-note")}</span>
                <input
                    class="input"
                    maxlength="500"
                    placeholder=move || tr!("plan-entry-note")
                    data-testid="plan-entry-note"
                    prop:value=move || note.get()
                    on:pointerdown=|event| event.stop_propagation()
                    on:click=|event| event.stop_propagation()
                    on:input=move |event| note.set(event_target_value(&event))
                    on:focus=move |_| note_focused.set(true)
                    on:blur=move |_| {
                        note_focused.set(false);
                        save_note();
                    }
                    on:change=move |_| save_note()
                />
            </label>
            <div class="plan-entry-actions">
                <OrderButtons
                    can_up=can_move_up.into()
                    can_down=can_move_down.into()
                    up_label=Signal::derive(move || tr!("plan-entry-up").to_string())
                    down_label=Signal::derive(move || tr!("plan-entry-down").to_string())
                    move_label=Signal::derive(move || tr!("plan-entry-move").to_string())
                    up_test_id="plan-entry-up"
                    down_test_id="plan-entry-down"
                    move_test_id="plan-entry-move"
                    button_class="plan-entry-order"
                    on_up=Callback::new(move |event| {
                        actions.move_by.run((entry_id, -1));
                        blur_button(&event);
                    })
                    on_down=Callback::new(move |event| {
                        actions.move_by.run((entry_id, 1));
                        blur_button(&event);
                    })
                    on_move=Callback::new(move |_| actions.open_place.run(entry_id))
                />
                <button
                    class="btn btn-ghost btn-sm plan-entry-remove"
                    type="button"
                    aria-label=move || tr!("plan-entry-remove")
                    title=move || tr!("plan-entry-remove")
                    data-testid="plan-entry-remove"
                    on:click=move |_| actions.remove.run(entry_id)
                >
                    <TrashIcon />
                </button>
                <Show when=move || {
                    entries
                        .get()
                        .into_iter()
                        .find(|item| item.id == entry_id)
                        .is_some_and(|item| item.section == PlanSection::Repeat)
                }>
                    <button
                        class="btn btn-ghost btn-sm plan-entry-finish"
                        type="button"
                        data-testid="plan-entry-finish"
                        disabled=move || pending.get()
                        on:click=move |_| {
                            if plan_only.get() {
                                actions.leave.run(entry_id);
                            } else if in_program.get() {
                                finish();
                            } else {
                                confirming.set(true);
                            }
                        }
                    >
                        {move || tr!("plan-entry-finish")}
                    </button>
                </Show>
            </div>
        </article>
        <crate::components::confirm_dialog::ConfirmDeleteDialog
            open=confirming
            pending
            title=Signal::derive(move || tr!("plan-finish-title").to_string())
            message=Signal::derive(move || tr!("plan-finish-confirm").to_string())
            confirm_label=Signal::derive(move || tr!("plan-entry-finish").to_string())
            confirm_test_id="plan-confirm-finish"
            cancel_test_id="plan-cancel-finish"
            on_confirm=Callback::new(move |_| finish())
            popup_test_id="plan-finish-confirmation"
            dialog_test_id="plan-finish-dialog"
        />
    }
}

fn pointer_target_in_note(event: &leptos::ev::PointerEvent) -> bool {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;
        event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .and_then(|target| target.closest(".plan-entry-note").ok().flatten())
            .is_some()
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = event;
        false
    }
}

fn blur_button(event: &leptos::ev::MouseEvent) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        if let Some(target) = event.current_target()
            && let Ok(button) = target.dyn_into::<web_sys::HtmlElement>()
        {
            let _ = button.blur();
        }
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = event;
    }
}

pub(super) fn section_entries(entries: &[PlanEntry], section: PlanSection) -> Vec<PlanEntry> {
    let mut items: Vec<_> = entries
        .iter()
        .filter(|entry| entry.section == section)
        .cloned()
        .collect();
    items.sort_by_key(|entry| (entry.position, entry.id));
    items
}

pub(super) fn section_index(entries: &[PlanEntry], entry_id: uuid::Uuid) -> Option<usize> {
    let entry = entries.iter().find(|item| item.id == entry_id)?;
    section_entries(entries, entry.section)
        .iter()
        .position(|item| item.id == entry_id)
}

pub(super) fn catalog_songs(
    reference: ProgramEntryRef,
    catalog: &[WishlistItem],
) -> Vec<WishlistItem> {
    match reference {
        ProgramEntryRef::Song(id) => catalog
            .iter()
            .filter(|item| item.id == id)
            .cloned()
            .collect(),
        ProgramEntryRef::Medley(id) => {
            let mut songs: Vec<_> = catalog
                .iter()
                .filter(|item| item.medley_id == Some(id))
                .cloned()
                .collect();
            songs.sort_by_key(|item| item.medley_position);
            songs
        }
    }
}

fn catalog_song<'a>(entry: &PlanEntry, catalog: &'a [WishlistItem]) -> Option<&'a WishlistItem> {
    match entry.kind {
        ProgramEntryRef::Song(id) => catalog.iter().find(|item| item.id == id),
        ProgramEntryRef::Medley(id) => catalog.iter().find(|item| item.medley_id == Some(id)),
    }
}

pub(super) fn entry_in_program(entry: &PlanEntry, catalog: &[WishlistItem]) -> bool {
    catalog_song(entry, catalog).is_some_and(|item| item.program_position.is_some())
}

pub(super) fn entry_plan_only(entry: &PlanEntry, catalog: &[WishlistItem]) -> bool {
    catalog_song(entry, catalog).is_some_and(|item| item.plan_only)
}

pub(super) fn entry_title(entry: &PlanEntry, catalog: &[WishlistItem]) -> String {
    catalog_song(entry, catalog)
        .map(|item| {
            item.medley_name
                .clone()
                .unwrap_or_else(|| item.title.clone())
        })
        .unwrap_or_default()
}

pub(super) fn detail_href(reference: ProgramEntryRef) -> String {
    match reference {
        ProgramEntryRef::Song(id) => format!("/song/{id}?from=plan"),
        ProgramEntryRef::Medley(id) => format!("/medley/{id}?from=plan"),
    }
}
