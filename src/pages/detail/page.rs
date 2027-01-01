use super::heading::OpenThreadCount;
use super::medley::{ExistingMedleyDetail, MedleyCreate};
use super::song::{ExistingSongDetail, SongCreate};
use crate::models::{Member, WishlistData};
use crate::pages::wishlist::api::wishlist_detail_list;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_location, use_params_map, use_query_map};

/// Where the back link, delete, and disband should return to.
pub(super) fn detail_return() -> (&'static str, &'static str) {
    match from_page().as_deref() {
        Some("plan") => ("/plan", "plan"),
        Some("program") => ("/", "program"),
        _ => ("/wishlist", "wishlist"),
    }
}

pub(super) fn detail_back_label(from: &str) -> String {
    match from {
        "plan" => tr!("plan-back").to_string(),
        "program" => tr!("program-back").to_string(),
        _ => tr!("wishlist-back-to-board").to_string(),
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
    let creating = Memo::new({
        let location = location.clone();
        move |_| {
            matches!(
                location.pathname.get().as_str(),
                "/song/new" | "/medley/new"
            )
        }
    });
    let wishlist = Resource::new(|| (), |_| async move { wishlist_detail_list().await });

    view! {
        <div class="detail-page">
            <Transition fallback=|| view! {
                <p class="muted">{move || tr!("wishlist-loading")}</p>
            }>
                {move || match member.get().flatten() {
                    Some(member) => match wishlist.get() {
                        Some(Ok(data)) if creating.get() || item_id.get().is_some() => view! {
                            <DetailLoaded id=item_id.get() data member is_medley=is_medley.get()/>
                        }
                        .into_any(),
                        Some(Ok(_)) => view! {
                            <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
                        }
                        .into_any(),
                        Some(Err(error)) => view! {
                            <p class="from-error" role="alert">{error.to_string()}</p>
                        }
                        .into_any(),
                        None => ().into_any(),
                    },
                    None => ().into_any(),
                }}
            </Transition>
        </div>
    }
}

#[component]
fn DetailLoaded(
    data: WishlistData,
    member: Member,
    is_medley: bool,
    id: Option<uuid::Uuid>,
) -> impl IntoView {
    let items = RwSignal::new(data.items);
    provide_context(RwSignal::new(data.metadata));
    provide_context(OpenThreadCount(RwSignal::new(0)));

    let loaded = items.get_untracked();
    if let Some(id) = id {
        if is_medley && loaded.iter().any(|item| item.medley_id == Some(id)) {
            let in_program = loaded
                .iter()
                .any(|item| item.medley_id == Some(id) && item.program_position.is_some());
            view! { <ExistingMedleyDetail id items member in_program/> }.into_any()
        } else if let Some(item) = loaded.into_iter().find(|item| !is_medley && item.id == id) {
            view! { <ExistingSongDetail item items member/> }.into_any()
        } else {
            view! {
                <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
            }
            .into_any()
        }
    } else if is_medley {
        view! { <MedleyCreate items member/> }.into_any()
    } else {
        view! { <SongCreate items member/> }.into_any()
    }
}
