use super::{
    add_dialog::PlanAddDialog,
    api::{plan_list, plan_remove_entry},
    board_drag::{create_move_queue, install_plan_drag, persist_move, reload_when_idle},
    catalog::{entry_plan_only, section_entries},
    dispose::PlanLeaveHost,
    drag::PlanDrag,
    entry::{PlanEntryActions, PlanEntryCard},
    place_dialog::{PlanPlaceDialog, section_title},
};
use crate::{
    components::icons::{PlusIcon, TrashIcon},
    models::{PlanData, PlanEntry, PlanSection, WishlistItem},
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
                    None => view! {
                        <section>
                            <h1>{tr!("nav-plan")}</h1>
                            <p>{tr!("plan-sign-in")}</p>
                            <a class="btn btn-primary" href=move || crate::auth::login_href("/plan")>{move || tr!("nav-login")}</a>
                        </section>
                    }.into_any(),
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

pub(super) fn reindex_section(entries: &mut [PlanEntry], section: PlanSection) {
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
    let mut target: Vec<_> = section_entries(entries, section)
        .into_iter()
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
    let drop_section = RwSignal::new(Option::<PlanSection>::None);
    provide_context(drop_section);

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

    install_plan_drag(
        drag, entries, catalog, save_error, leaving, reload, move_queue,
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
    let drop_section = expect_context::<RwSignal<Option<PlanSection>>>();
    let items = Memo::new(move |_| section_entries(&entries.get(), section));
    view! {
        <section
            class="plan-section card"
            class:is-pointer-drop-target=move || drop_section.get() == Some(section)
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
            <div class="plan-section-entries">
                <Show when=move || items.get().is_empty()>
                    <p class="muted" data-testid="plan-section-empty">{move || tr!("plan-section-empty")}</p>
                </Show>
                <For
                    each=move || items.get()
                    key=|entry| entry.id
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

pub(super) fn request_remove(
    entry_id: uuid::Uuid,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    leaving: RwSignal<Option<uuid::Uuid>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
    let plan_only = entries
        .get_untracked()
        .into_iter()
        .find(|entry| entry.id == entry_id)
        .is_some_and(|entry| entry_plan_only(&entry, &catalog.get_untracked()));
    if plan_only {
        leaving.set(Some(entry_id));
        return;
    }
    entries.update(|entries| {
        let section = entries
            .iter()
            .find(|entry| entry.id == entry_id)
            .map(|entry| entry.section);
        entries.retain(|entry| entry.id != entry_id);
        if let Some(section) = section {
            reindex_section(entries, section);
        }
    });
    save_error.set(None);
    leptos::task::spawn_local(async move {
        if let Err(error) = plan_remove_entry(entry_id).await {
            save_error.set(Some(error.to_string()));
            reload.run(());
        }
    });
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
