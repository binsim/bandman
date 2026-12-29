use super::medley::MedleyDetail;
use super::song::SongDetail;
use crate::models::{Member, WishlistData};
use crate::pages::wishlist::api::wishlist_detail_list;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_location, use_params_map, use_query_map};

/// Where the back link, delete, and disband should return to.
pub(super) fn detail_return() -> (&'static str, String) {
    match from_page().as_deref() {
        Some("plan") => ("/plan", tr!("plan-back").to_string()),
        Some("program") => ("/", tr!("program-back").to_string()),
        _ => ("/wishlist", tr!("wishlist-back-to-board").to_string()),
    }
}

pub(super) fn program_return_path() -> &'static str {
    match from_page().as_deref() {
        Some("plan") => "/plan",
        _ => "/",
    }
}

pub(super) fn detail_query() -> &'static str {
    match from_page().as_deref() {
        Some("plan") => "?from=plan",
        Some("program") => "?from=program",
        _ => "",
    }
}

fn from_page() -> Option<String> {
    use_query_map().with(|query| query.get("from").map(|value| value.to_string()))
}

#[component]
pub fn DetailPage() -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let location = use_location();
    let params = use_params_map();
    let item_id = Memo::new(move |_| {
        params.with(|params| {
            params
                .get("id")
                .as_deref()
                .and_then(|id| uuid::Uuid::parse_str(id).ok())
        })
    });
    let is_medley = Memo::new({
        let location = location.clone();
        move |_| location.pathname.get().starts_with("/medley")
    });
    let wishlist = Resource::new(|| (), |_| async move { wishlist_detail_list().await });

    view! {
        <div class="wishlist-detail-page">
            <Suspense fallback=|| view! {
                <p class="muted">{move || tr!("wishlist-loading")}</p>
            }>
                {move || match member.get().flatten() {
                    Some(member) => match (item_id.get(), wishlist.get()) {
                        (Some(id), Some(Ok(data))) => view! {
                            <DetailLoaded id data member is_medley=is_medley.get()/>
                        }.into_any(),
                        (_, Some(Err(error))) => view! {
                            <p class="from-error" role="alert">{error.to_string()}</p>
                        }.into_any(),
                        (None, _) => view! {
                            <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
                        }.into_any(),
                        (_, None) => ().into_any(),
                    },
                    None => view! {
                        <p>{move || tr!("wishlist-sign-in")}</p>
                        <a class="btn btn-primary" href=move || {
                            crate::auth::login_href_with_search(
                                &location.pathname.get(),
                                &location.search.get(),
                            )
                        }>{move || tr!("nav-login")}</a>
                    }.into_any(),
                }}
            </Suspense>
        </div>
    }
}

#[component]
fn DetailLoaded(
    id: uuid::Uuid,
    data: WishlistData,
    member: Member,
    is_medley: bool,
) -> impl IntoView {
    let items = RwSignal::new(data.items);
    provide_context(RwSignal::new(data.metadata));

    let loaded = items.get_untracked();
    let content = if is_medley {
        if loaded.iter().any(|item| item.medley_id == Some(id)) {
            let in_program = loaded
                .iter()
                .any(|item| item.medley_id == Some(id) && item.program_position.is_some());
            view! { <MedleyDetail id items member in_program/> }.into_any()
        } else {
            view! {
                <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
            }
            .into_any()
        }
    } else if let Some(item) = loaded.into_iter().find(|item| item.id == id) {
        view! { <SongDetail item items member/> }.into_any()
    } else {
        view! {
            <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
        }
        .into_any()
    };

    view! {
        <div class="wishlist-detail-content">
            {content}
        </div>
    }
    .into_any()
}
