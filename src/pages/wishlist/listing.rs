use super::{
    cards::SongCardBody,
    grouping::{
        WishlistCategoryGroup, WishlistDisplayEntry, category_label,
        group_wishlist_items_by_category,
    },
    medley::WishlistMedley,
};
use crate::{
    components::drag_drop::{
        DragDropArea, DragItem, Draggable, Drop, DropTarget, Droppable, click_target_is_interactive,
    },
    models::{Member, SongMetadataOptions, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WishlistDrag(pub uuid::Uuid);

impl DropTarget for Option<uuid::Uuid> {
    fn drop_key(&self) -> String {
        self.map(|id| id.to_string())
            .unwrap_or_else(|| "uncategorized".to_string())
    }
}

impl DragItem for WishlistDrag {
    type Target = Option<uuid::Uuid>;

    fn key(&self) -> String {
        self.0.to_string()
    }

    fn decode_target(value: &str) -> Option<Self::Target> {
        if value == "uncategorized" {
            Some(None)
        } else {
            uuid::Uuid::parse_str(value).ok().map(Some)
        }
    }
}

#[component]
pub(super) fn WishlistListing(
    items: RwSignal<Vec<WishlistItem>>,
    visible_items: Memo<Vec<WishlistItem>>,
    current_member: Member,
    show_needs_feedback: RwSignal<bool>,
    on_filter_changed: Callback<bool>,
    on_category_moved: Callback<(uuid::Uuid, Option<uuid::Uuid>)>,
) -> AnyView {
    let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
    let category_groups = Memo::new(move |_| {
        group_wishlist_items_by_category(visible_items.get(), metadata_options.get().categories)
    });
    let member_store = StoredValue::new(current_member);
    view! {
        <section class="card wishlist-listing">
            <header class="wishlist-listing-header">
                <a
                    class="btn btn-primary btn-sm"
                    href="/medley/new"
                    data-testid="wishlist-create-medley"
                >
                    {move || tr!("wishlist-medley-start")}
                </a>
            </header>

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
            <Show when=move || items.get().is_empty()>
                <p class="wishlist-empty">{move || tr!("wishlist-empty")}</p>
            </Show>
            <Show when=move || !items.get().is_empty() && visible_items.get().is_empty()>
                <p class="wishlist-empty">{move || tr!("wishlist-no-feedback-pending")}</p>
            </Show>
            <DragDropArea
                on_drop=Callback::new(move |drop: Drop<WishlistDrag>| {
                    let source = items
                        .get_untracked()
                        .iter()
                        .find(|item| item.id == drop.item.0)
                        .map(item_category_id);
                    if source != Some(drop.target) {
                        on_category_moved.run((drop.item.0, drop.target));
                    }
                })
            >
                <div class="wishlist-category-groups">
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
                                <Droppable target=category_id exact=true>
                                    <section
                                        class="wishlist-category-group"
                                        data-testid="wishlist-category-group"
                                        data-category-id=category_target
                                    >
                                        <div class="wishlist-category-header">
                                            <h3>{category_name}</h3>
                                            <span class="wishlist-category-count">{move || entry_count.get().to_string()}</span>
                                        </div>
                                        <div class="wishlist-items" data-drop-list="">
                                            <Show
                                                when=move || !group_entries.get().is_empty()
                                                fallback=|| view! { <p class="wishlist-column-empty">{move || tr!("wishlist-column-empty")}</p> }
                                            >
                                                <For
                                                    each=move || group_entries.get()
                                                    key=WishlistDisplayEntry::key
                                                    children=move |entry| match entry {
                                                        WishlistDisplayEntry::Song(item) => {
                                                            let item_id = item.id;
                                                            view! {
                                                                <div class="wishlist-medley-song">
                                                                    <Draggable item=WishlistDrag(item_id)>
                                                                        <WishlistRow
                                                                            item=*item
                                                                            current_member=member_store.read_value().clone()
                                                                        />
                                                                    </Draggable>
                                                                </div>
                                                            }
                                                            .into_any()
                                                        }
                                                        WishlistDisplayEntry::Medley { id } => view! {
                                                            <WishlistMedley
                                                                id
                                                                items
                                                            />
                                                        }
                                                        .into_any(),
                                                    }
                                                />
                                            </Show>
                                        </div>
                                        <div class="wishlist-category-actions">
                                            <a
                                                class="btn btn-ghost btn-sm wishlist-add-song-column"
                                                href=match category_id {
                                                    Some(id) => format!("/song/new?category={id}"),
                                                    None => "/song/new".to_string(),
                                                }
                                                data-testid=format!("wishlist-add-song-category-{}", category_id.map(|id| id.to_string()).unwrap_or_else(|| "uncategorized".to_string()))
                                            >
                                                {move || tr!("wishlist-add-button")}
                                            </a>
                                        </div>
                                    </section>
                                </Droppable>
                            }
                        }
                    />
                </div>
            </DragDropArea>
        </section>
    }
    .into_any()
}

pub(super) fn apply_wishlist_category(
    items: RwSignal<Vec<WishlistItem>>,
    metadata_options: RwSignal<SongMetadataOptions>,
    item_id: uuid::Uuid,
    category_id: Option<uuid::Uuid>,
) {
    let category = metadata_options
        .get_untracked()
        .categories
        .into_iter()
        .find(|category| Some(category.id) == category_id);
    items.update(|items| {
        let medley_id = items
            .iter()
            .find(|item| item.id == item_id)
            .and_then(|item| item.medley_id);
        for item in items.iter_mut().filter(|item| {
            item.id == item_id || medley_id.is_some_and(|id| item.medley_id == Some(id))
        }) {
            item.song_category = category.clone();
            if item.medley_id.is_some() {
                item.medley_category = category.clone();
            }
        }
        super::grouping::sort_wishlist_items(items);
    });
}

fn item_category_id(item: &WishlistItem) -> Option<uuid::Uuid> {
    if item.medley_id.is_some() {
        item.medley_category.as_ref().map(|category| category.id)
    } else {
        item.song_category.as_ref().map(|category| category.id)
    }
}

#[component]
fn WishlistRow(item: WishlistItem, current_member: Member) -> AnyView {
    let item = RwSignal::new(item);
    let item_id = item.get_untracked().id;
    let navigate = use_navigate();
    let member_id = current_member.id;

    view! {
        <article
            class="wishlist-item"
            class:needs-feedback=move || {
                !item.get().feedback.iter().any(|feedback| feedback.member_id == member_id)
            }
            on:click=move |event: leptos::ev::MouseEvent| {
                event.stop_propagation();
                if !click_target_is_interactive(&event) {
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
