use super::{
    grouping::{WishlistCategoryGroup, WishlistDisplayEntry, group_wishlist_items_by_category},
    medley::{WishlistMedley, WishlistMedleyControls},
    metadata::SongMetadataBadges,
    modify_song::CreateSong,
    wishlist_feedback_form::WishlistFeedbackControl,
};
use crate::{
    components::layout::PopupModal,
    models::{Member, SongMetadataAssignment, SongMetadataOptions, WishlistFeedback, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[derive(Clone, Copy)]
#[cfg_attr(feature = "ssr", allow(dead_code))]
pub(super) struct PointerDragState {
    pub(super) item_id: uuid::Uuid,
    pointer_id: i32,
    pub(super) start_x: i32,
    pub(super) start_y: i32,
    pub(super) pointer_x: i32,
    pub(super) pointer_y: i32,
    source_category: Option<uuid::Uuid>,
    pub(super) dragging: bool,
    pub(super) target_category: Option<Option<uuid::Uuid>>,
}

#[cfg(feature = "hydrate")]
fn category_at_point(x: i32, y: i32) -> Option<Option<uuid::Uuid>> {
    let document = web_sys::window()?.document()?;
    let target = document.element_from_point(x as f32, y as f32)?;
    let column = target.closest("[data-category-id]").ok()??;
    let category_id = column.get_attribute("data-category-id")?;
    Some(if category_id.is_empty() {
        None
    } else {
        uuid::Uuid::parse_str(&category_id).ok()
    })
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn event_target_is_interactive(event: &leptos::ev::PointerEvent) -> bool {
    use wasm_bindgen::JsCast;

    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| {
            target
                .closest("button, input, select, textarea, [role='button']")
                .ok()
                .flatten()
        })
        .is_some()
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub(super) fn click_target_is_interactive(event: &leptos::ev::MouseEvent) -> bool {
    use wasm_bindgen::JsCast;

    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| {
            target
                .closest("a, button, input, select, textarea, [role='button']")
                .ok()
                .flatten()
        })
        .is_some()
}

#[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
pub(super) fn click_target_is_interactive(_: &leptos::ev::MouseEvent) -> bool {
    false
}

pub(super) fn start_pointer_drag(
    pointer_drag: RwSignal<Option<PointerDragState>>,
    item_id: uuid::Uuid,
    source_category: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    if event_target_is_interactive(event) {
        return;
    }

    pointer_drag.set(Some(PointerDragState {
        item_id,
        pointer_id: event.pointer_id(),
        start_x: event.client_x(),
        start_y: event.client_y(),
        pointer_x: event.client_x(),
        pointer_y: event.client_y(),
        source_category,
        dragging: false,
        target_category: None,
    }));
}

pub(super) fn pointer_drag_transform(
    pointer_drag: RwSignal<Option<PointerDragState>>,
    item_id: uuid::Uuid,
) -> Signal<String> {
    Signal::derive(move || {
        pointer_drag
            .get()
            .filter(|drag| drag.item_id == item_id && drag.dragging)
            .map(|drag| {
                format!(
                    "translate3d({}px, {}px, 0) scale(1.02)",
                    drag.pointer_x - drag.start_x,
                    drag.pointer_y - drag.start_y
                )
            })
            .unwrap_or_else(|| "translate3d(0, 0, 0)".to_string())
    })
}

#[component]
pub(super) fn WishlistListing(
    items: RwSignal<Vec<WishlistItem>>,
    visible_items: Memo<Vec<WishlistItem>>,
    on_song_created: Callback<WishlistItem>,
    current_member: Member,
    show_needs_feedback: RwSignal<bool>,
    on_filter_changed: Callback<bool>,
    selecting_medley: RwSignal<bool>,
    new_medley_name: RwSignal<String>,
    selected_songs: RwSignal<Vec<uuid::Uuid>>,
    medley_pending: RwSignal<bool>,
    medley_error: RwSignal<Option<String>>,
    on_create_medley: Callback<()>,
    on_start_creating_medley: Callback<Option<uuid::Uuid>>,
    on_category_moved: Callback<(uuid::Uuid, Option<uuid::Uuid>)>,
    on_disband_medley: Callback<uuid::Uuid>,
    on_medley_renamed: Callback<(uuid::Uuid, String)>,
    on_remove_medley_item: Callback<(uuid::Uuid, uuid::Uuid)>,
    on_move_medley_item: Callback<(uuid::Uuid, uuid::Uuid, i32)>,
) -> AnyView {
    let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
    let category_groups = Memo::new(move |_| {
        group_wishlist_items_by_category(visible_items.get(), metadata_options.get().categories)
    });
    let member_store = StoredValue::new(current_member);
    let pointer_drag = RwSignal::new(None::<PointerDragState>);
    provide_context(on_category_moved);
    provide_context(medley_pending);
    provide_context(pointer_drag);
    #[cfg(feature = "hydrate")]
    {
        let move_listener = window_event_listener(
            leptos::ev::pointermove,
            move |event: leptos::ev::PointerEvent| {
                let Some(mut drag) = pointer_drag.get_untracked() else {
                    return;
                };
                if event.pointer_id() != drag.pointer_id {
                    return;
                }
                let delta_x = event.client_x() - drag.start_x;
                let delta_y = event.client_y() - drag.start_y;
                if !drag.dragging && delta_x * delta_x + delta_y * delta_y > 64 {
                    drag.dragging = true;
                }
                if drag.dragging {
                    event.prevent_default();
                    drag.pointer_x = event.client_x();
                    drag.pointer_y = event.client_y();
                    drag.target_category = category_at_point(event.client_x(), event.client_y());
                    pointer_drag.set(Some(drag));
                }
            },
        );
        let up_listener = window_event_listener(
            leptos::ev::pointerup,
            move |event: leptos::ev::PointerEvent| {
                let Some(drag) = pointer_drag.get_untracked() else {
                    return;
                };
                if event.pointer_id() != drag.pointer_id {
                    return;
                }
                let target_category =
                    category_at_point(event.client_x(), event.client_y()).or(drag.target_category);
                if drag.dragging {
                    event.prevent_default();
                }
                if drag.dragging
                    && let Some(target_category) = target_category
                    && target_category != drag.source_category
                {
                    on_category_moved.run((drag.item_id, target_category));
                }
                pointer_drag.set(None);
            },
        );
        let cancel_listener = window_event_listener(
            leptos::ev::pointercancel,
            move |event: leptos::ev::PointerEvent| {
                if pointer_drag
                    .get_untracked()
                    .is_some_and(|drag| drag.pointer_id == event.pointer_id())
                {
                    pointer_drag.set(None);
                }
            },
        );
        on_cleanup(move || {
            move_listener.remove();
            up_listener.remove();
            cancel_listener.remove();
        });
    }
    view! {
        <section class="card wishlist-listing">
            <header class="wishlist-listing-header">
                <h2 id="wishlist-list-title">{move || tr!("wishlist-list-title")}
                    <span class="muted">{move || tr!("wishlist-count", {"count" => items.get().len().to_string()})}</span>
                </h2>

                <Show when=move || !selecting_medley.get()>
                    <button
                        class="btn btn-primary btn-sm"
                        type="button"
                        on:click=move |_| on_start_creating_medley.run(None)
                        data-testid="wishlist-create-medley"
                    >
                        {move || tr!("wishlist-medley-start")}
                    </button>
                </Show>
            </header>

            <Show when=move || !selecting_medley.get()>
                <div class="wishlist-list-header-actions">
                    <div class="wishlist-filter" role="group" aria-label=move || tr!("wishlist-filter-label")>
                        <button
                            class="wishlist-filter-button"
                            class:is-active=move || show_needs_feedback.get()
                            type="button"
                            aria-pressed=move || show_needs_feedback.get().to_string()
                            on:click=move |_| on_filter_changed.run(true)
                            data-testid="filter-feedback-needed"
                        >
                            {move || tr!("wishlist-filter-needs-feedback")}
                        </button>
                        <button
                            class="wishlist-filter-button"
                            class:is-active=move || !show_needs_feedback.get()
                            type="button"
                            aria-pressed=move || (!show_needs_feedback.get()).to_string()
                            on:click=move |_| on_filter_changed.run(false)
                            data-testid="filter-all-songs"
                        >
                            {move || tr!("wishlist-filter-all")}
                        </button>
                    </div>
                </div>
            </Show>
            <WishlistMedleyControls
                selecting_medley
                new_medley_name
                selected_songs
                candidates=Memo::new(move |_| {
                    items.get().into_iter().filter(|item| item.medley_id.is_none()).collect()
                })
                medley_pending
                medley_error
                on_create_medley
            />
            <Show when=move || items.get().is_empty()>
                <p class="wishlist-empty">{move || tr!("wishlist-empty")}</p>
            </Show>
            <Show when=move || !items.get().is_empty() && visible_items.get().is_empty()>
                <p class="wishlist-empty">{move || tr!("wishlist-no-feedback-pending")}</p>
            </Show>
            <div
                class="wishlist-category-groups"
                class:is-pointer-dragging=move || {
                    pointer_drag.get().is_some_and(|drag| drag.dragging)
                }
            >
                <For
                    each=move || category_groups.get()
                    key=WishlistCategoryGroup::key
                    children=move |group| {
                        let group_key = group.key();
                        let category_name = group
                            .category
                            .as_ref()
                            .map(|category| category.name.clone())
                            .unwrap_or_else(|| tr!("wishlist-uncategorized"));
                        let category_id = group.category.as_ref().map(|category| category.id);
                        let category_target = category_id.map(|id| id.to_string()).unwrap_or_default();
                        let group_entries = Memo::new(move |_| {
                            category_groups
                                .get()
                                .into_iter()
                                .find(|group| group.key() == group_key)
                                .map(|group| group.entries)
                                .unwrap_or_default()
                        });
                        let entry_count = Memo::new(move |_| group_entries.get().len());
                        view! {
                            <section
                                class="wishlist-category-group"
                                data-testid="wishlist-category-group"
                                data-category-id=category_target
                                class:is-pointer-drop-target=move || {
                                    pointer_drag.get().is_some_and(|drag| {
                                        drag.dragging && drag.target_category == Some(category_id)
                                    })
                                }
                            >
                                <div class="wishlist-category-header">
                                    <h3>{category_name}</h3>
                                    <span class="wishlist-category-count">{move || entry_count.get().to_string()}</span>
                                </div>
                                <div class="wishlist-category-actions">
                                    <WishlistCategoryActions
                                        items
                                        category_id
                                        medley_pending
                                        on_created=on_song_created
                                        on_start_creating_medley
                                    />
                                </div>
                                <div class="wishlist-items">
                                    <Show
                                        when=move || !group_entries.get().is_empty()
                                        fallback=|| view! { <p class="wishlist-column-empty">{move || tr!("wishlist-column-empty")}</p> }
                                    >
                                        <WishlistItemList
                                            items
                                            entries=group_entries
                                            current_member=member_store.read_value().clone()
                                            selecting_medley
                                            medley_pending
                                            on_disband_medley
                                            on_medley_renamed
                                            on_remove_medley_item
                                            on_move_medley_item
                                        />
                                    </Show>
                                </div>
                            </section>
                        }
                    }
                />
            </div>
        </section>
    }
    .into_any()
}

#[component]
fn WishlistCategoryActions(
    items: RwSignal<Vec<WishlistItem>>,
    category_id: Option<uuid::Uuid>,
    medley_pending: RwSignal<bool>,
    on_created: Callback<WishlistItem>,
    on_start_creating_medley: Callback<Option<uuid::Uuid>>,
) -> impl IntoView {
    let created = Callback::new(move |item| {
        on_created.run(item);
    });
    view! {
        <CreateSong
            items
            on_created=created
            medley_pending
            category_id=category_id.unwrap_or_default()
            trigger_test_id=format!("wishlist-add-song-category-{}", category_id.map(|id| id.to_string()).unwrap_or_else(|| "uncategorized".to_string()))
        />
        <button
            class="btn btn-ghost btn-sm"
            type="button"
            on:click=move |_| on_start_creating_medley.run(category_id)
            data-testid=format!("wishlist-create-medley-category-{}", category_id.map(|id| id.to_string()).unwrap_or_else(|| "uncategorized".to_string()))
        >
            {move || tr!("wishlist-medley-start")}
        </button>
    }
}

#[component]
fn WishlistItemList(
    items: RwSignal<Vec<WishlistItem>>,
    entries: Memo<Vec<WishlistDisplayEntry>>,
    current_member: Member,
    selecting_medley: RwSignal<bool>,
    medley_pending: RwSignal<bool>,
    on_disband_medley: Callback<uuid::Uuid>,
    on_medley_renamed: Callback<(uuid::Uuid, String)>,
    on_remove_medley_item: Callback<(uuid::Uuid, uuid::Uuid)>,
    on_move_medley_item: Callback<(uuid::Uuid, uuid::Uuid, i32)>,
) -> AnyView {
    let on_feedback_changed = Callback::new(
        move |(item_id, feedback): (uuid::Uuid, Option<WishlistFeedback>)| {
            items.update(|items| {
                if let Some(item) = items.iter_mut().find(|item| item.id == item_id) {
                    item.feedback
                        .retain(|existing| existing.member_id != current_member.id);
                    if let Some(feedback) = feedback {
                        item.feedback.push(feedback);
                    }
                }
            });
        },
    );
    view! {
        <For
            each=move || entries.get()
            key=WishlistDisplayEntry::key
            children=move |entry| {
                view! {
                    <WishlistListEntry
                        entry
                        items
                        current_member=current_member.clone()
                        selecting_medley
                        medley_pending
                        on_disband_medley
                        on_medley_renamed
                        on_remove_medley_item
                        on_move_medley_item
                        on_feedback_changed
                    />
                }.into_any()
            }
        />
    }
    .into_any()
}

#[component]
fn WishlistListEntry(
    entry: WishlistDisplayEntry,
    items: RwSignal<Vec<WishlistItem>>,
    current_member: Member,
    selecting_medley: RwSignal<bool>,
    medley_pending: RwSignal<bool>,
    on_disband_medley: Callback<uuid::Uuid>,
    on_medley_renamed: Callback<(uuid::Uuid, String)>,
    on_remove_medley_item: Callback<(uuid::Uuid, uuid::Uuid)>,
    on_move_medley_item: Callback<(uuid::Uuid, uuid::Uuid, i32)>,
    on_feedback_changed: Callback<(uuid::Uuid, Option<WishlistFeedback>)>,
) -> AnyView {
    match entry {
        WishlistDisplayEntry::Song(item) => view! {
            <WishlistListItem
                item=*item
                current_member
                selecting_medley
                medley_pending
                on_feedback_changed
                on_remove_medley_item
                on_move_medley_item
                can_manage_medley=false
            />
        }
        .into_any(),
        WishlistDisplayEntry::Medley { id } => view! {
            <WishlistMedley
                id
                items
                current_member
                selecting_medley
                medley_pending
                on_disband_medley
                on_medley_renamed
                on_remove_medley_item
                on_move_medley_item
                on_feedback_changed
            />
        }
        .into_any(),
    }
}

#[component]
pub(super) fn WishlistListItem(
    item: WishlistItem,
    current_member: Member,
    selecting_medley: RwSignal<bool>,
    medley_pending: RwSignal<bool>,
    on_feedback_changed: Callback<(uuid::Uuid, Option<WishlistFeedback>)>,
    on_remove_medley_item: Callback<(uuid::Uuid, uuid::Uuid)>,
    on_move_medley_item: Callback<(uuid::Uuid, uuid::Uuid, i32)>,
    can_manage_medley: bool,
) -> AnyView {
    let editing_medley_id = expect_context::<RwSignal<Option<uuid::Uuid>>>();
    let editing_medley_song_ids = expect_context::<RwSignal<Vec<uuid::Uuid>>>();
    let item_id = item.id;
    let medley_id = item.medley_id;
    let grouped = medley_id.is_some();
    let item_position = item.medley_position;
    let item_group_size = item.medley_size;
    view! {
        <div class="wishlist-medley-song">
            <Show when=move || editing_medley_id.get().is_some() && !grouped && !selecting_medley.get()>
                <label class="wishlist-medley-select">
                    <input
                        type="checkbox"
                        aria-label=move || tr!("wishlist-medley-select-song")
                        prop:checked=move || editing_medley_song_ids.get().contains(&item_id)
                        on:change=move |_| editing_medley_song_ids.update(|selected| {
                            if selected.contains(&item_id) {
                                selected.retain(|selected_id| *selected_id != item_id);
                            } else {
                                selected.push(item_id);
                            }
                        })
                        disabled=move || medley_pending.get()
                    />
                </label>
            </Show>
            <WishlistRow
                item
                current_member
                on_feedback_changed
            />
            <Show when=move || grouped && can_manage_medley>
                <div class="wishlist-medley-order-controls">
                    <button
                        class="btn btn-ghost btn-sm"
                        type="button"
                        aria-label=move || tr!("wishlist-medley-move-up")
                        title=move || tr!("wishlist-medley-move-up")
                        on:click=move |_| {
                            if let Some(medley_id) = medley_id {
                                on_move_medley_item.run((medley_id, item_id, -1));
                            }
                        }
                        disabled=move || medley_pending.get() || item_position == Some(0)
                    >
                        "↑"
                    </button>
                    <button
                        class="btn btn-ghost btn-sm"
                        type="button"
                        aria-label=move || tr!("wishlist-medley-move-down")
                        title=move || tr!("wishlist-medley-move-down")
                        on:click=move |_| {
                            if let Some(medley_id) = medley_id {
                                on_move_medley_item.run((medley_id, item_id, 1));
                            }
                        }
                        disabled=move || medley_pending.get() || item_position.map(|position| Some(position as i64 + 1) == item_group_size).unwrap_or(true)
                    >
                        "↓"
                    </button>
                </div>
                <button
                    class="btn btn-ghost btn-sm wishlist-medley-remove"
                    type="button"
                    aria-label=move || tr!("wishlist-medley-remove-song")
                    title=move || tr!("wishlist-medley-remove-song")
                    on:click=move |_| {
                        if let Some(medley_id) = medley_id {
                            on_remove_medley_item.run((medley_id, item_id));
                        }
                    }
                    disabled=move || medley_pending.get()
                >
                    "×"
                </button>
            </Show>
        </div>
    }
    .into_any()
}

#[component]
pub(super) fn WishlistRow(
    item: WishlistItem,
    current_member: Member,
    on_feedback_changed: Callback<(uuid::Uuid, Option<WishlistFeedback>)>,
) -> AnyView {
    let item = RwSignal::new(item);
    let item_id = item.get_untracked().id;

    let medley_management_active = expect_context::<RwSignal<bool>>();
    let pointer_drag = expect_context::<RwSignal<Option<PointerDragState>>>();
    let drag_transform = pointer_drag_transform(pointer_drag, item_id);
    let navigate = use_navigate();
    let metadata = Signal::derive(move || SongMetadataAssignment {
        category: item.get().song_category.clone(),
        labels: item.get().labels.clone(),
    });
    let member_id = current_member.id;

    view! {
        <article
            class="wishlist-item"
            class:needs-feedback=move || {
                !item.get().feedback.iter().any(|feedback| feedback.member_id == member_id)
            }
            class:is-pointer-draggable=move || {
                !medley_management_active.get() && item.get().medley_id.is_none()
            }
            class:is-pointer-dragging=move || {
                !medley_management_active.get()
                    && item.get().medley_id.is_none()
                    && pointer_drag
                        .get()
                        .is_some_and(|drag| drag.item_id == item_id && drag.dragging)
            }
            style:transform=move || {
                if !medley_management_active.get() && item.get().medley_id.is_none() {
                    drag_transform.get()
                } else {
                    "translate3d(0, 0, 0)".to_string()
                }
            }
            on:pointerdown=move |event: leptos::ev::PointerEvent| {
                let item = item.get_untracked();
                if medley_management_active.get_untracked() || item.medley_id.is_some() {
                    return;
                }

                start_pointer_drag(
                    pointer_drag,
                    item_id,
                    item.song_category.map(|category| category.id),
                    &event,
                );
            }
            on:dragstart=move |event: leptos::ev::DragEvent| event.prevent_default()
            on:click=move |event: leptos::ev::MouseEvent| {
                event.stop_propagation();
                if !click_target_is_interactive(&event) {
                    navigate(&format!("/wishlist/song/{item_id}"), Default::default());
                }
            }
            data-testid="wishlist-item"
            data-song-id=move || item.get().id.to_string()
            data-song-name=move || item.get().title
        >
            <div class="wishlist-item-line">
                <div class="wishlist-song-summary">
                    <div>
                        <h3>
                            <a
                                class="wishlist-item-title-link"
                                href=format!("/wishlist/song/{item_id}")
                                data-testid="wishlist-open-details"
                            >
                                {move || item.get().title}
                            </a>
                        </h3>
                        <Show when=move || item.get().artist.is_some()>
                            <span class="wishlist-artist">{move || item.get().artist}</span>
                        </Show>
                    </div>
                    <div>
                        <Show when=move || item.get().link_title.is_some()>
                            <a
                                class="wishlist-badge wishlist-link"
                                href=move || item.get().link
                                target="_blank"
                                rel="noopener noreferrer"
                                title=move || item.get().link_title.unwrap_or_default()
                            >
                                {move || item.get().link_title.unwrap_or_default()}
                            </a>
                        </Show>
                        <Show when=move || item.get().tempo.is_some()>
                            <span class="wishlist-badge wishlist-music-detail">
                                {move || tr!("wishlist-tempo-badge", {"tempo" => item.get().tempo.unwrap_or_default().to_string()})}
                            </span>
                        </Show>
                        <Show when=move || item.get().musical_key.is_some()>
                            <span class="wishlist-badge wishlist-music-detail">{move || item.get().musical_key.unwrap_or_default()}</span>
                        </Show>
                    </div>
                    <SongMetadataBadges assignment=metadata />
                </div>
                <Show
                    clone:current_member
                    when=move || !medley_management_active.get()
                >
                    <div class="wishlist-item-actions">
                        <WishlistFeedbackControl
                            item
                            current_member=current_member.clone()
                            on_feedback_changed
                        />
                        <Show when=move || item.get().medley_id.is_none()>
                            <WishlistMoveControl
                                item_id=Signal::derive(move || item_id)
                                current_category_id=Signal::derive(move || {
                                    item.get().song_category.as_ref().map(|category| category.id)
                                })
                            />
                        </Show>
                    </div>
                </Show>
            </div>
        </article>
    }
    .into_any()
}

#[component]
pub(super) fn WishlistMoveControl(
    #[prop(into)] item_id: Signal<uuid::Uuid>,
    current_category_id: Signal<Option<uuid::Uuid>>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let on_category_moved = expect_context::<Callback<(uuid::Uuid, Option<uuid::Uuid>)>>();
    let pending = expect_context::<RwSignal<bool>>();
    let open = RwSignal::new(false);
    view! {
        <button
            class="btn btn-ghost btn-sm wishlist-move-category"
            type="button"
            aria-haspopup="dialog"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| open.set(true)
            disabled=move || pending.get()
            data-testid="wishlist-move-category"
        >
            {move || tr!("wishlist-move-category")}
        </button>
        <Show when=move || open.get()>
            <PopupModal data_testid="wishlist-move-category-popup">
                <section
                    class="wishlist-move-category-sheet"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("wishlist-move-category")
                >
                    <header>
                        <h2>{move || tr!("wishlist-move-category")}</h2>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            on:click=move |_| open.set(false)
                            aria-label=move || tr!("wishlist-close-edit")
                        >"×"</button>
                    </header>
                    <div class="wishlist-move-category-options">
                        <button
                            class="wishlist-move-category-option"
                            type="button"
                            aria-pressed=move || current_category_id.get().is_none().to_string()
                            on:click=move |_| {
                                on_category_moved.run((item_id.get(), None));
                                open.set(false);
                            }
                            disabled=move || pending.get() || current_category_id.get().is_none()
                            data-testid="wishlist-move-category-uncategorized"
                        >
                            {move || tr!("wishlist-uncategorized")}
                        </button>
                        <For
                            each=move || options.get().categories
                            key=|category| category.id
                            children=move |category| {
                                let category_id = category.id;
                                let category_name = category.name.clone();
                                view! {
                                    <button
                                        class="wishlist-move-category-option"
                                        type="button"
                                        aria-pressed=move || (current_category_id.get() == Some(category_id)).to_string()
                                        on:click=move |_| {
                                            on_category_moved.run((item_id.get(), Some(category_id)));
                                            open.set(false);
                                        }
                                        disabled=move || pending.get() || current_category_id.get() == Some(category_id)
                                        data-testid=format!("wishlist-move-category-{category_id}")
                                    >
                                        {category_name}
                                    </button>
                                }
                            }
                        />
                    </div>
                </section>
            </PopupModal>
        </Show>
    }
}
