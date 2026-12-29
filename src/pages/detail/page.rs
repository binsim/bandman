use super::medley::MedleyDetail;
use super::song::SongDetail;
use crate::models::{Member, WishlistData};
use crate::pages::wishlist::api::wishlist_detail_list;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_params_map;

#[component]
pub fn SongDetailPage() -> impl IntoView {
    view! { <DetailPage is_medley=false/> }
}

#[component]
pub fn MedleyDetailPage() -> impl IntoView {
    view! { <DetailPage is_medley=true/> }
}

#[component]
fn DetailPage(is_medley: bool) -> impl IntoView {
    let member = expect_context::<Resource<Option<Member>>>();
    let params = use_params_map();
    let item_id = Memo::new(move |_| {
        params.with(|params| {
            params
                .get("id")
                .as_deref()
                .and_then(|id| uuid::Uuid::parse_str(id).ok())
        })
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
                            <DetailLoaded id data member is_medley/>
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
                        <a class="btn btn-primary" href={
                            let location = leptos_router::hooks::use_location();
                            move || {
                                let pathname = location.pathname.get();
                                let search = location.search.get();
                                if search.is_empty() {
                                    crate::auth::login_href(&pathname)
                                } else {
                                    crate::auth::login_href(&format!("{pathname}?{search}"))
                                }
                            }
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

    let content = if is_medley {
        if items
            .get_untracked()
            .iter()
            .any(|item| item.medley_id == Some(id))
        {
            let in_program = items
                .get_untracked()
                .iter()
                .any(|item| item.medley_id == Some(id) && item.program_position.is_some());
            view! { <MedleyDetail id items member in_program/> }.into_any()
        } else {
            view! {
                <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
            }
            .into_any()
        }
    } else if let Some(item) = items.get_untracked().into_iter().find(|item| item.id == id) {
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
