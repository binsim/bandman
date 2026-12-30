use super::{
    cards::SongCardBody,
    grouping::{
        WishlistCategoryGroup, WishlistDisplayEntry, category_label,
        group_wishlist_items_by_category,
    },
    medley::{WishlistMedley, WishlistMedleyControls},
    modify_song::CreateSong,
};
#[cfg(feature = "hydrate")]
use crate::pages::drag_session::listen_pointer_drag;
use crate::{
    models::{Member, SongMetadataOptions, WishlistItem, WishlistStatus},
    pages::drag_session::{
        PointerDrag, drag_disabled, follow_transform, pointer_target_is_interactive,
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[derive(Clone, Copy)]
pub(super) struct WishlistDrag {
    pub(super) item_id: uuid::Uuid,
    #[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
    source_category: Option<uuid::Uuid>,
    #[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
    target_category: Option<Option<uuid::Uuid>>,
}

pub(super) type PointerDragState = PointerDrag<WishlistDrag>;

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

pub(super) fn start_pointer_drag(
    pointer_drag: RwSignal<Option<PointerDragState>>,
    item_id: uuid::Uuid,
    source_category: Option<uuid::Uuid>,
    event: &leptos::ev::PointerEvent,
) {
    if drag_disabled() || pointer_target_is_interactive(event) {
        return;
    }

    pointer_drag.set(Some(PointerDrag::begin(
        WishlistDrag {
            item_id,
            source_category,
            target_category: None,
        },
        event,
        (0, 0),
        false,
    )));
}

pub(super) fn pointer_drag_transform(
    pointer_drag: RwSignal<Option<PointerDragState>>,
    item_id: uuid::Uuid,
) -> Signal<String> {
    Signal::derive(move || {
        pointer_drag
            .get()
            .filter(|drag| drag.payload.item_id == item_id && drag.dragging)
            .map(|drag| follow_transform(drag.x - drag.start_x, drag.y - drag.start_y))
            .unwrap_or_else(|| "translate3d(0, 0, 0)".to_string())
    })
}

#[component]
pub(super) fn WishlistListing(
    items: RwSignal<Vec<WishlistItem>>,
    visible_items: Memo<Vec<WishlistItem>>,
    on_song_created: Callback<WishlistItem>,
    current_member: Member,
    filter: RwSignal<super::page::WishlistFilter>,
    on_filter_changed: Callback<super::page::WishlistFilter>,
    selecting_medley: RwSignal<bool>,
    new_medley_name: RwSignal<String>,
    selected_songs: RwSignal<Vec<uuid::Uuid>>,
    medley_pending: RwSignal<bool>,
    medley_error: RwSignal<Option<String>>,
    on_create_medley: Callback<()>,
    #[cfg_attr(feature = "ssr", allow(unused_variables))] on_category_moved: Callback<(
        uuid::Uuid,
        Option<uuid::Uuid>,
    )>,
) -> AnyView {
    let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
    let category_groups = Memo::new(move |_| {
        group_wishlist_items_by_category(visible_items.get(), metadata_options.get().categories)
    });
    let member_store = StoredValue::new(current_member);
    let pointer_drag = RwSignal::new(None::<PointerDragState>);
    provide_context(pointer_drag);
    #[cfg(feature = "hydrate")]
    {
        listen_pointer_drag(
            pointer_drag,
            true,
            move |mut drag| {
                drag.payload.target_category = category_at_point(drag.x, drag.y);
                pointer_drag.set(Some(drag));
            },
            move |drag, x, y| {
                let target_category = category_at_point(x, y).or(drag.payload.target_category);
                if drag.dragging
                    && let Some(target_category) = target_category
                    && target_category != drag.payload.source_category
                {
                    on_category_moved.run((drag.payload.item_id, target_category));
                }
            },
            |_| {},
        );
    }
    view! {
        <section class="card wishlist-listing">
            <header class="wishlist-listing-header">
                <Show when=move || !selecting_medley.get()>
                    <button
                        class="btn btn-primary btn-sm"
                        type="button"
                        on:click=move |_| {
                            selected_songs.set(Vec::new());
                            medley_error.set(None);
                            selecting_medley.set(true);
                        }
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
                            class:is-active=move || filter.get() == super::page::WishlistFilter::NeedsFeedback
                            type="button"
                            aria-pressed=move || {
                                (filter.get() == super::page::WishlistFilter::NeedsFeedback).to_string()
                            }
                            on:click=move |_| {
                                on_filter_changed.run(super::page::WishlistFilter::NeedsFeedback)
                            }
                            data-testid="filter-feedback-needed"
                        >
                            {move || tr!("wishlist-filter-needs-feedback")}
                        </button>
                        <button
                            class="wishlist-filter-button"
                            class:is-active=move || filter.get() == super::page::WishlistFilter::Current
                            type="button"
                            aria-pressed=move || {
                                (filter.get() == super::page::WishlistFilter::Current).to_string()
                            }
                            on:click=move |_| on_filter_changed.run(super::page::WishlistFilter::Current)
                            data-testid="filter-all-songs"
                        >
                            {move || tr!("wishlist-filter-all")}
                        </button>
                        <button
                            class="wishlist-filter-button"
                            class:is-active=move || filter.get() == super::page::WishlistFilter::Rejected
                            type="button"
                            aria-pressed=move || {
                                (filter.get() == super::page::WishlistFilter::Rejected).to_string()
                            }
                            on:click=move |_| on_filter_changed.run(super::page::WishlistFilter::Rejected)
                            data-testid="filter-rejected"
                        >
                            {move || tr!("wishlist-filter-rejected")}
                        </button>
                    </div>
                </div>
            </Show>
            <WishlistMedleyControls
                selecting_medley
                new_medley_name
                selected_songs
                candidates=Memo::new(move |_| {
                    items
                        .get()
                        .into_iter()
                        .filter(|item| {
                            item.medley_id.is_none()
                                && item.status != crate::models::WishlistStatus::Rejected
                        })
                        .collect()
                })
                medley_pending
                medley_error
                on_create_medley
            />
            <Show when=move || items.get().is_empty()>
                <p class="wishlist-empty">{move || tr!("wishlist-empty")}</p>
            </Show>
            <Show when=move || !items.get().is_empty() && visible_items.get().is_empty()>
                <p class="wishlist-empty">
                    {move || match filter.get() {
                        super::page::WishlistFilter::NeedsFeedback => {
                            tr!("wishlist-no-feedback-pending")
                        }
                        super::page::WishlistFilter::Rejected => tr!("wishlist-no-rejected"),
                        super::page::WishlistFilter::Current => tr!("wishlist-no-current"),
                    }}
                </p>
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
                                        drag.dragging
                                            && drag.payload.target_category == Some(category_id)
                                    })
                                }
                            >
                                <div class="wishlist-category-header">
                                    <h3>{category_name}</h3>
                                    <span class="wishlist-category-count">{move || entry_count.get().to_string()}</span>
                                </div>
                                <div class="wishlist-items">
                                    <Show
                                        when=move || !group_entries.get().is_empty()
                                        fallback=|| view! { <p class="wishlist-column-empty">{move || tr!("wishlist-column-empty")}</p> }
                                    >
                                        <For
                                            each=move || group_entries.get()
                                            key=WishlistDisplayEntry::key
                                            children=move |entry| match entry {
                                                WishlistDisplayEntry::Song(item) => view! {
                                                    <div class="wishlist-medley-song">
                                                        <WishlistRow
                                                            item=*item
                                                            current_member=member_store.read_value().clone()
                                                            selecting_medley
                                                        />
                                                    </div>
                                                }
                                                .into_any(),
                                                WishlistDisplayEntry::Medley { id } => view! {
                                                    <WishlistMedley
                                                        id
                                                        items
                                                        selecting_medley
                                                    />
                                                }
                                                .into_any(),
                                            }
                                        />
                                    </Show>
                                </div>
                                <div class="wishlist-category-actions">
                                    <CreateSong
                                        items
                                        on_created=on_song_created
                                        medley_pending
                                        category_id
                                        trigger_test_id=format!("wishlist-add-song-category-{}", category_id.map(|id| id.to_string()).unwrap_or_else(|| "uncategorized".to_string()))
                                    />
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
fn WishlistRow(
    item: WishlistItem,
    current_member: Member,
    selecting_medley: RwSignal<bool>,
) -> AnyView {
    let item = RwSignal::new(item);
    let item_id = item.get_untracked().id;

    let pointer_drag = expect_context::<RwSignal<Option<PointerDragState>>>();
    let drag_transform = pointer_drag_transform(pointer_drag, item_id);
    let navigate = use_navigate();
    let member_id = current_member.id;

    view! {
        <article
            class="wishlist-item"
            class:needs-feedback=move || {
                !item.get().feedback.iter().any(|feedback| feedback.member_id == member_id)
            }
            class:is-pointer-draggable=move || {
                !selecting_medley.get() && item.get().medley_id.is_none()
            }
            class:is-pointer-dragging=move || {
                !selecting_medley.get()
                    && item.get().medley_id.is_none()
                    && pointer_drag
                        .get()
                        .is_some_and(|drag| drag.payload.item_id == item_id && drag.dragging)
            }
            style:transform=move || {
                if !selecting_medley.get() && item.get().medley_id.is_none() {
                    drag_transform.get()
                } else {
                    "translate3d(0, 0, 0)".to_string()
                }
            }
            on:pointerdown=move |event: leptos::ev::PointerEvent| {
                let item = item.get_untracked();
                if selecting_medley.get_untracked() || item.medley_id.is_some() {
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
                if !crate::pages::drag_session::click_target_is_interactive(&event) {
                    navigate(&format!("/song/{item_id}"), Default::default());
                }
            }
            data-testid="wishlist-item"
            data-song-id=move || item.get().id.to_string()
            data-song-name=move || item.get().title
        >
            <div class="wishlist-item-line">
                <SongCardBody
                    item=item.get()
                    href=format!("/song/{item_id}")
                    extra=view! {
                        <Show when=move || item.get().status == WishlistStatus::InProgress>
                            <span class="wishlist-badge wishlist-status-badge" data-testid="wishlist-status-in-progress">
                                {move || tr!("wishlist-issue-in-progress")}
                            </span>
                        </Show>
                        <Show when=move || item.get().status == WishlistStatus::Ready>
                            <span class="wishlist-badge wishlist-status-badge is-ready" data-testid="wishlist-status-ready">
                                {move || tr!("wishlist-issue-ready")}
                            </span>
                        </Show>
                        <Show when=move || {
                            item.get().feedback.iter().any(|feedback| feedback.member_id == member_id)
                        }>
                            <span class="wishlist-badge wishlist-own-feedback" data-testid="wishlist-own-feedback">
                                {move || {
                                    item.get()
                                        .feedback
                                        .iter()
                                        .find(|feedback| feedback.member_id == member_id)
                                        .map(|feedback| category_label(feedback.category))
                                        .unwrap_or_default()
                                }}
                            </span>
                        </Show>
                    }.into_any()
                />
            </div>
        </article>
    }
    .into_any()
}
