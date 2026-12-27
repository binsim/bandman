use super::{
    api::{plan_finish_entry, plan_remove_entry, plan_set_note},
    catalog::{catalog_songs, detail_href, entry_in_program, entry_plan_only},
    dispose::{PlanSongLeaveDialog, dispose_song},
    drag::{PlanDrag, start_entry_drag},
};
use crate::{
    components::icons::{ChevronDownIcon, ChevronUpIcon, MoveIcon, TrashIcon},
    models::{PlanEntry, PlanSection, ProgramEntryRef, WishlistItem},
    pages::{
        pointer_drag::click_target_is_interactive,
        wishlist::cards::{MedleyCardInner, SongCardBody},
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[derive(Clone, Copy)]
pub(super) struct PlanEntryActions {
    pub move_by: Callback<(uuid::Uuid, i32)>,
    pub open_place: Callback<uuid::Uuid>,
}

#[component]
pub(super) fn PlanEntryCard(
    entry: PlanEntry,
    entries: RwSignal<Vec<PlanEntry>>,
    wishlist: RwSignal<Vec<WishlistItem>>,
    program: RwSignal<Vec<WishlistItem>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) -> impl IntoView {
    let drag = expect_context::<RwSignal<Option<PlanDrag>>>();
    let actions = expect_context::<PlanEntryActions>();
    let entry_id = entry.id;
    let section = entry.section;
    let kind = entry.kind;
    let navigate = use_navigate();
    let note = RwSignal::new(entry.note.clone().unwrap_or_default());
    let confirming = RwSignal::new(false);
    let leaving = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let leave_error = RwSignal::new(Option::<String>::None);

    let songs = { Memo::new(move |_| catalog_songs(kind, &wishlist.get(), &program.get())) };
    let in_program = {
        let entry = entry.clone();
        Memo::new(move |_| entry_in_program(&entry, &wishlist.get(), &program.get()))
    };
    let plan_only = {
        let entry = entry.clone();
        Memo::new(move |_| entry_plan_only(&entry, &wishlist.get(), &program.get()))
    };
    let can_move_up = Memo::new(move |_| {
        entries
            .get()
            .into_iter()
            .find(|item| item.id == entry_id)
            .is_some_and(|item| item.position > 0)
    });
    let can_move_down = Memo::new(move |_| {
        let current = entries.get();
        let Some(item) = current.iter().find(|item| item.id == entry_id) else {
            return false;
        };
        let last = current
            .iter()
            .filter(|other| other.section == item.section)
            .map(|other| other.position)
            .max()
            .unwrap_or(0);
        item.position < last
    });

    let save_note = move || {
        let value = note.get_untracked();
        leptos::task::spawn_local(async move {
            if let Err(error) = plan_set_note(entry_id, Some(value)).await {
                save_error.set(Some(error.to_string()));
                reload.run(());
            }
        });
    };

    let remove = move || {
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        leptos::task::spawn_local(async move {
            match plan_remove_entry(entry_id).await {
                Ok(()) => reload.run(()),
                Err(error) => save_error.set(Some(error.to_string())),
            }
            pending.set(false);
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
            on:pointerdown=move |event| start_entry_drag(drag, entry_id, &event)
            on:dragstart=move |event: leptos::ev::DragEvent| event.prevent_default()
            on:click=move |event: leptos::ev::MouseEvent| {
                if click_target_is_interactive(&event) {
                    return;
                }
                navigate(&detail_href(kind), Default::default());
            }
        >
            {match kind {
                ProgramEntryRef::Song(_) => {
                    let href = detail_href(kind);
                    view! {
                        <div class="wishlist-item-line">
                            {move || songs.get().into_iter().next().map(|song| view! {
                                <SongCardBody item=song href=href.clone()/>
                            })}
                        </div>
                    }.into_any()
                }
                ProgramEntryRef::Medley(_) => {
                    let href = detail_href(kind);
                    view! { <MedleyCardInner songs=songs.into() href=href/> }.into_any()
                }
            }}
            <label class="plan-entry-note">
                <span class="sr-only">{move || tr!("plan-entry-note")}</span>
                <input
                    class="input"
                    maxlength="500"
                    placeholder=move || tr!("plan-entry-note")
                    data-testid="plan-entry-note"
                    prop:value=move || note.get()
                    on:input=move |event| note.set(event_target_value(&event))
                    on:change=move |_| save_note()
                />
            </label>
            <div class="plan-entry-actions">
                <button
                    class="btn btn-ghost btn-sm plan-entry-order"
                    type="button"
                    aria-label=move || tr!("plan-entry-up")
                    title=move || tr!("plan-entry-up")
                    disabled=move || !can_move_up.get()
                    on:click=move |event| {
                        actions.move_by.run((entry_id, -1));
                        blur_button(&event);
                    }
                    data-testid="plan-entry-up"
                >
                    <ChevronUpIcon />
                </button>
                <button
                    class="btn btn-ghost btn-sm plan-entry-order"
                    type="button"
                    aria-label=move || tr!("plan-entry-down")
                    title=move || tr!("plan-entry-down")
                    disabled=move || !can_move_down.get()
                    on:click=move |event| {
                        actions.move_by.run((entry_id, 1));
                        blur_button(&event);
                    }
                    data-testid="plan-entry-down"
                >
                    <ChevronDownIcon />
                </button>
                <button
                    class="btn btn-ghost btn-sm plan-entry-move"
                    type="button"
                    aria-label=move || tr!("plan-entry-move")
                    title=move || tr!("plan-entry-move")
                    on:click=move |_| actions.open_place.run(entry_id)
                    data-testid="plan-entry-move"
                >
                    <MoveIcon />
                </button>
                <button
                    class="btn btn-ghost btn-sm plan-entry-remove"
                    type="button"
                    aria-label=move || tr!("plan-entry-remove")
                    title=move || tr!("plan-entry-remove")
                    data-testid="plan-entry-remove"
                    disabled=move || pending.get()
                    on:click=move |_| {
                        if plan_only.get() {
                            leaving.set(true);
                        } else {
                            remove();
                        }
                    }
                >
                    <TrashIcon />
                </button>
                <Show when=move || section == PlanSection::Repeat>
                    <button
                        class="btn btn-ghost btn-sm plan-entry-finish"
                        type="button"
                        data-testid="plan-entry-finish"
                        disabled=move || pending.get()
                        on:click=move |_| {
                            if plan_only.get() {
                                leaving.set(true);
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
        <Show when=move || confirming.get()>
            <crate::pages::wishlist::detail_chrome::ConfirmDeleteDialog
                popup_test_id="plan-finish-confirmation"
                dialog_test_id="plan-finish-dialog"
                title=Signal::derive(move || tr!("plan-finish-title").to_string())
                message=Signal::derive(move || tr!("plan-finish-confirm").to_string())
                confirm_label=Signal::derive(move || tr!("plan-entry-finish").to_string())
                confirm_test_id="plan-confirm-finish"
                cancel_test_id="plan-cancel-finish"
                pending=pending.into()
                error=Signal::derive(|| None)
                on_confirm=Callback::new(move |_| finish())
                on_cancel=Callback::new(move |_| confirming.set(false))
            />
        </Show>
        <Show when=move || leaving.get()>
            <PlanSongLeaveDialog
                name=Signal::derive(move || {
                    songs.get().first().map(|song| song.title.clone()).unwrap_or_default()
                })
                pending
                error=leave_error
                on_delete=Callback::new(move |_| {
                    dispose_song(
                        entry_id,
                        true,
                        pending,
                        leave_error,
                        reload,
                        Callback::new(move |_| leaving.set(false)),
                    );
                })
                on_program=Callback::new(move |_| {
                    dispose_song(
                        entry_id,
                        false,
                        pending,
                        leave_error,
                        reload,
                        Callback::new(move |_| leaving.set(false)),
                    );
                })
                on_cancel=Callback::new(move |_| leaving.set(false))
            />
        </Show>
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
