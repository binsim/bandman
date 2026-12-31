use super::{
    api::{wishlist_list, wishlist_move_category},
    grouping::sort_wishlist_items,
    listing::WishlistListing,
};
use crate::models::{Member, WishlistData, WishlistItem, WishlistStatus};
use leptos::prelude::*;
use leptos_fluent::tr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WishlistFilter {
    Current,
    NeedsFeedback,
    Rejected,
}

#[cfg(feature = "hydrate")]
impl WishlistFilter {
    fn from_storage(value: &str) -> Self {
        match value {
            "true" | "needs-feedback" => Self::NeedsFeedback,
            "rejected" => Self::Rejected,
            _ => Self::Current,
        }
    }

    fn as_storage(self) -> &'static str {
        match self {
            Self::Current => "false",
            Self::NeedsFeedback => "needs-feedback",
            Self::Rejected => "rejected",
        }
    }
}

fn is_current_wish(item: &WishlistItem) -> bool {
    item.status != WishlistStatus::Rejected
}

#[component]
pub fn WishlistPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<crate::models::Member>>>();
    let wishlist = Resource::new(|| (), |_| async move { wishlist_list().await });
    view! {
        <div class="wishlist-page">
            <Suspense fallback=|| view! {
                <section>
                    <h1>{move || tr!("nav-wishlist")}</h1>
                    <p class="muted">{move || tr!("wishlist-loading")}</p>
                </section>
            }>
                {move || match member.get().flatten() {
                    Some(member) => {
                        match wishlist.get() {
                            Some(Ok(data)) => view! {
                                <WishlistLoaded
                                    initial_data=data
                                    current_member=member
                                />
                            }.into_any(),
                            Some(Err(error)) => view! {
                                <section>
                                    <h1>{tr!("nav-wishlist")}</h1>
                                    <p class="from-error" role="alert">{error.to_string()}</p>
                                </section>
                            }.into_any(),
                            None => ().into_any(),
                        }
                    }
                    None => ().into_any(),
                }}
            </Suspense>
        </div>
    }
}

#[component]
fn WishlistLoaded(initial_data: WishlistData, current_member: Member) -> AnyView {
    let items = RwSignal::new(initial_data.items);
    let metadata_options = RwSignal::new(initial_data.metadata);
    provide_context(metadata_options);
    let filter = RwSignal::new(WishlistFilter::Current);
    #[cfg(feature = "hydrate")]
    let filter_storage_key = format!("bandman-wishlist-needs-feedback-{0}", current_member.id);
    #[cfg(feature = "hydrate")]
    {
        let load_filter_storage_key = filter_storage_key.clone();
        Effect::new(move |_| {
            if let Some(window) = web_sys::window()
                && let Ok(Some(storage)) = window.local_storage()
                && let Ok(Some(value)) = storage.get_item(&load_filter_storage_key)
            {
                filter.set(WishlistFilter::from_storage(&value));
            }
        });
    }
    let on_filter_changed = Callback::new(move |next: WishlistFilter| {
        filter.set(next);
        #[cfg(feature = "hydrate")]
        {
            if let Some(window) = web_sys::window()
                && let Ok(Some(storage)) = window.local_storage()
            {
                let _ = storage.set_item(&filter_storage_key, next.as_storage());
            }
        }
    });
    let category_pending = RwSignal::new(false);
    let category_error = RwSignal::new(Option::<String>::None);
    let visible_items = Memo::new(move |_| {
        let items = items.get();
        match filter.get() {
            WishlistFilter::Rejected => items
                .into_iter()
                .filter(|item| item.status == WishlistStatus::Rejected)
                .collect::<Vec<_>>(),
            WishlistFilter::NeedsFeedback => {
                let current: Vec<_> = items.into_iter().filter(is_current_wish).collect();
                let medleys_with_pending_feedback: std::collections::HashSet<_> = current
                    .iter()
                    .filter(|item| {
                        !item
                            .feedback
                            .iter()
                            .any(|feedback| feedback.member_id == current_member.id)
                    })
                    .filter_map(|item| item.medley_id)
                    .collect();
                current
                    .into_iter()
                    .filter(|item| {
                        item.medley_id
                            .map(|medley_id| medleys_with_pending_feedback.contains(&medley_id))
                            .unwrap_or_else(|| {
                                !item
                                    .feedback
                                    .iter()
                                    .any(|feedback| feedback.member_id == current_member.id)
                            })
                    })
                    .collect::<Vec<_>>()
            }
            WishlistFilter::Current => items.into_iter().filter(is_current_wish).collect(),
        }
    });
    let move_category = Callback::new(
        move |(item_id, category_id): (uuid::Uuid, Option<uuid::Uuid>)| {
            if category_pending.get() {
                return;
            }
            category_pending.set(true);
            category_error.set(None);
            leptos::task::spawn_local(async move {
                match wishlist_move_category(item_id, category_id).await {
                    Ok(()) => {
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
                                item.id == item_id
                                    || medley_id.is_some_and(|id| item.medley_id == Some(id))
                            }) {
                                item.song_category = category.clone();
                                if item.medley_id.is_some() {
                                    item.medley_category = category.clone();
                                }
                            }
                            sort_wishlist_items(items);
                        });
                    }
                    Err(message) => category_error.set(Some(message.to_string())),
                }
                category_pending.set(false);
            });
        },
    );
    view! {
        <section class="wishlist-hero">
            <h1>{move || tr!("nav-wishlist")}</h1>
        </section>
        <Show when=move || category_error.get().is_some()>
            <p class="form-error" role="alert">{move || category_error.get().unwrap_or_default()}</p>
        </Show>
        <WishlistListing
            items
            visible_items
            current_member
            filter
            on_filter_changed
            on_category_moved=move_category
        />
    }
    .into_any()
}
