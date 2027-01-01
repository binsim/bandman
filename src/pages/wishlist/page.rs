use super::{
    api::{wishlist_list, wishlist_move_category},
    listing::{WishlistListing, apply_wishlist_category},
};
use crate::models::{Member, WishlistData};
use leptos::prelude::*;
use leptos_fluent::tr;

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
    let show_needs_feedback = RwSignal::new(false);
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
                show_needs_feedback.set(value != "false");
            }
        });
    }
    let on_filter_changed = Callback::new(move |show: bool| {
        show_needs_feedback.set(show);
        #[cfg(feature = "hydrate")]
        {
            if let Some(window) = web_sys::window()
                && let Ok(Some(storage)) = window.local_storage()
            {
                let _ = storage.set_item(&filter_storage_key, if show { "true" } else { "false" });
            }
        }
    });
    let category_pending = RwSignal::new(false);
    let category_error = RwSignal::new(Option::<String>::None);
    let visible_items = Memo::new(move |_| {
        let items = items.get();
        if show_needs_feedback.get() {
            let medleys_with_pending_feedback: std::collections::HashSet<_> = items
                .iter()
                .filter(|item| {
                    !item
                        .feedback
                        .iter()
                        .any(|feedback| feedback.member_id == current_member.id)
                })
                .filter_map(|item| item.medley_id)
                .collect();
            items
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
        } else {
            items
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
                        apply_wishlist_category(items, metadata_options, item_id, category_id)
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
            show_needs_feedback
            on_filter_changed
            on_category_moved=move_category
        />
    }
    .into_any()
}
