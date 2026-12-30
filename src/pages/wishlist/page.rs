use super::{
    api::{wishlist_create_medley, wishlist_list, wishlist_move_category},
    grouping::sort_wishlist_items,
    listing::WishlistListing,
    medley::{medley_error_message, medley_name_taken},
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
                    None => view! {
                        <section>
                            <h1>{tr!("nav-wishlist")}</h1>
                            <p>{tr!("wishlist-sign-in")}</p>
                            <a class="btn btn-primary" href=move || crate::auth::login_href("/wishlist")>{move || tr!("nav-login")}</a>
                        </section>
                    }.into_any(),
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
    let selecting_medley = RwSignal::new(false);
    let new_medley_name = RwSignal::new(String::new());
    let selected_songs = RwSignal::new(Vec::<uuid::Uuid>::new());
    let medley_pending = RwSignal::new(false);
    let medley_error = RwSignal::new(Option::<String>::None);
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
    let on_song_created = Callback::new(move |item: WishlistItem| {
        items.update(|items| {
            items.push(item);
            sort_wishlist_items(items);
        });
    });
    let creator_id = current_member.id;
    let creator_name = current_member.name.clone();
    let create_medley = Callback::new(move |_: ()| {
        let selected = selected_songs.get();
        let name = new_medley_name.get();
        let creator_name = creator_name.clone();
        if medley_name_taken(&items.get_untracked(), &name, None) {
            medley_error.set(Some(tr!("wishlist-duplicate-medley")));
            return;
        }
        medley_pending.set(true);
        medley_error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_create_medley(selected.clone(), name.clone(), None).await {
                Ok(medley_id) => {
                    items.update(|items| {
                        for (index, id) in selected.iter().enumerate() {
                            if let Some(item) = items.iter_mut().find(|item| item.id == *id) {
                                item.medley_id = Some(medley_id);
                                item.medley_position = Some(index as i32);
                                item.medley_size = Some(selected.len() as i64);
                                item.medley_created_by_id = Some(creator_id);
                                item.medley_created_by = Some(creator_name.clone());
                                item.medley_name = Some(name.clone());
                                item.medley_category = None;
                                item.song_category = None;
                                item.medley_labels.clear();
                            }
                        }
                        sort_wishlist_items(items);
                    });
                    on_filter_changed.run(WishlistFilter::Current);
                    selected_songs.set(Vec::new());
                    selecting_medley.set(false);
                    new_medley_name.set(String::new());
                }
                Err(message) => medley_error.set(Some(medley_error_message(message))),
            }
            medley_pending.set(false);
        });
    });
    let move_category = Callback::new(
        move |(item_id, category_id): (uuid::Uuid, Option<uuid::Uuid>)| {
            if medley_pending.get() {
                return;
            }
            medley_pending.set(true);
            medley_error.set(None);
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
                    Err(message) => medley_error.set(Some(message.to_string())),
                }
                medley_pending.set(false);
            });
        },
    );
    view! {
        <section class="wishlist-hero">
            <h1>{move || tr!("nav-wishlist")}</h1>
        </section>
        <WishlistListing
            items
            visible_items
            on_song_created
            current_member
            filter
            on_filter_changed
            selecting_medley
            new_medley_name
            selected_songs
            medley_pending
            medley_error
            on_create_medley=create_medley
            on_category_moved=move_category
        />
    }
    .into_any()
}
