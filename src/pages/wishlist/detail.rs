use super::{
    api::{
        wishlist_create_medley, wishlist_disband_medley, wishlist_list, wishlist_move_medley_item,
        wishlist_remove_medley_item,
    },
    listing::PointerDragState,
    medley::{WishlistMedley, WishlistSongPicker},
    metadata::SongMetadataBadges,
    modify_song::{DeleteConfirmationForm, EditSongForm},
};
use crate::{
    components::layout::PopupModal,
    models::{Member, MemberRole, SongMetadataAssignment, WishlistData, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_params_map};

#[component]
pub fn WishlistSongDetailPage() -> impl IntoView {
    view! { <WishlistDetailPage is_medley=false/> }
}

#[component]
pub fn WishlistMedleyDetailPage() -> impl IntoView {
    view! { <WishlistDetailPage is_medley=true/> }
}

#[component]
fn WishlistDetailPage(is_medley: bool) -> impl IntoView {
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
    let wishlist = Resource::new(|| (), |_| async move { wishlist_list().await });

    view! {
        <main class="wishlist-detail-page">
            <Suspense fallback=|| view! {
                <p class="muted">{move || tr!("wishlist-loading")}</p>
            }>
                {move || match member.get().flatten() {
                    Some(member) => match (item_id.get(), wishlist.get()) {
                        (Some(id), Some(Ok(data))) => view! {
                            <WishlistDetailLoaded id data member is_medley/>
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
                        <a class="btn btn-primary" href="/login">{move || tr!("nav-login")}</a>
                    }.into_any(),
                }}
            </Suspense>
        </main>
    }
}

#[component]
fn WishlistDetailLoaded(
    id: uuid::Uuid,
    data: WishlistData,
    member: Member,
    is_medley: bool,
) -> impl IntoView {
    let items = RwSignal::new(data.items);
    let metadata_options = RwSignal::new(data.metadata);
    provide_context(metadata_options);
    let medley_management_active = RwSignal::new(false);
    provide_context(medley_management_active);
    provide_context(RwSignal::new(Option::<uuid::Uuid>::None));
    provide_context(RwSignal::new(Vec::<uuid::Uuid>::new()));
    provide_context(RwSignal::new(None::<uuid::Uuid>));
    provide_context(RwSignal::new(None::<PointerDragState>));
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let navigate = use_navigate();

    let on_updated = Callback::new(move |updated: WishlistItem| {
        items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == updated.id) {
                *item = updated;
            }
        });
    });
    let on_deleted = Callback::new({
        let navigate = navigate.clone();
        move |_: uuid::Uuid| {
            navigate("/wishlist", Default::default());
        }
    });

    let content = if is_medley {
        let medley_id = items
            .get_untracked()
            .iter()
            .find(|item| item.medley_id == Some(id))
            .and_then(|item| item.medley_id);
        if medley_id.is_none() {
            view! {
                <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
            }
            .into_any()
        } else {
            let medley_id = medley_id.unwrap_or_default();
            let on_disband = Callback::new({
                let navigate = navigate.clone();
                move |id| {
                    if pending.get() {
                        return;
                    }
                    pending.set(true);
                    error.set(None);
                    let navigate = navigate.clone();
                    leptos::task::spawn_local(async move {
                        match wishlist_disband_medley(id).await {
                            Ok(()) => navigate("/wishlist", Default::default()),
                            Err(message) => error.set(Some(message.to_string())),
                        }
                        pending.set(false);
                    });
                }
            });
            let on_remove = Callback::new(move |(medley_id, item_id)| {
                if pending.get() {
                    return;
                }
                pending.set(true);
                error.set(None);
                leptos::task::spawn_local(async move {
                    match wishlist_remove_medley_item(medley_id, item_id).await {
                        Ok(()) => match wishlist_list().await {
                            Ok(data) => items.set(data.items),
                            Err(message) => error.set(Some(message.to_string())),
                        },
                        Err(message) => error.set(Some(message.to_string())),
                    }
                    pending.set(false);
                });
            });
            let on_move = Callback::new(
                move |(medley_id, item_id, delta): (uuid::Uuid, uuid::Uuid, i32)| {
                    if pending.get() {
                        return;
                    }
                    pending.set(true);
                    error.set(None);
                    leptos::task::spawn_local(async move {
                        match wishlist_move_medley_item(medley_id, item_id, delta).await {
                            Ok(ordered_ids) => items.update(|items| {
                                for (position, id) in ordered_ids.iter().enumerate() {
                                    if let Some(item) = items.iter_mut().find(|item| item.id == *id)
                                    {
                                        item.medley_position = Some(position as i32);
                                    }
                                }
                            }),
                            Err(message) => error.set(Some(message.to_string())),
                        }
                        pending.set(false);
                    });
                },
            );
            let member_id = member.id;
            let on_feedback = Callback::new(
                move |(item_id, feedback): (
                    uuid::Uuid,
                    Option<crate::models::WishlistFeedback>,
                )| {
                    items.update(|items| {
                        if let Some(item) = items.iter_mut().find(|item| item.id == item_id) {
                            item.feedback.retain(|entry| entry.member_id != member_id);
                            if let Some(feedback) = feedback {
                                item.feedback.push(feedback);
                            }
                        }
                    });
                },
            );
            let on_renamed = Callback::new(|_: (uuid::Uuid, String)| {});
            view! {
                <a class="wishlist-detail-back" href="/wishlist">{move || tr!("wishlist-back-to-board")}</a>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
                <WishlistMedley
                    id=medley_id
                    items
                    current_member=member.clone()
                    selecting_medley=RwSignal::new(false)
                    medley_pending=pending
                    on_disband_medley=on_disband
                    on_medley_renamed=on_renamed
                    on_remove_medley_item=on_remove
                    on_move_medley_item=on_move
                    on_feedback_changed=on_feedback
                    detail_mode=true
                />
            }
            .into_any()
        }
    } else {
        let Some(initial_item) = items.get_untracked().into_iter().find(|item| item.id == id)
        else {
            return view! {
                <main class="wishlist-detail-page">
                    <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
                </main>
            }
            .into_any();
        };
        let item = RwSignal::new(initial_item);
        let editing = RwSignal::new(false);
        let edit_pending = RwSignal::new(false);
        let confirm_delete = RwSignal::new(false);
        let can_edit = member.role == MemberRole::Admin
            || item.get_untracked().proposed_by_id == Some(member.id);
        let start_medley = RwSignal::new(false);
        let medley_name = RwSignal::new(String::new());
        let selected_ids = RwSignal::new(vec![id]);
        let medley_pending = RwSignal::new(false);
        let medley_error = RwSignal::new(Option::<String>::None);
        let candidates = Memo::new(move |_| {
            items
                .get()
                .into_iter()
                .filter(|candidate| candidate.medley_id.is_none() && candidate.id != id)
                .collect::<Vec<_>>()
        });
        let create_medley = Callback::new(move |_| {
            if medley_pending.get() {
                return;
            }
            medley_pending.set(true);
            medley_error.set(None);
            let ids = selected_ids.get();
            let name = medley_name.get();
            let category_id = item
                .get()
                .song_category
                .as_ref()
                .map(|category| category.id);
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match wishlist_create_medley(ids, name, category_id).await {
                    Ok(medley_id) => {
                        navigate(&format!("/wishlist/medley/{medley_id}"), Default::default())
                    }
                    Err(message) => medley_error.set(Some(message.to_string())),
                }
                medley_pending.set(false);
            });
        });
        let metadata = Signal::derive(move || SongMetadataAssignment {
            category: item.get().song_category.clone(),
            labels: item.get().labels.clone(),
        });
        view! {
            <a class="wishlist-detail-back" href="/wishlist">{move || tr!("wishlist-back-to-board")}</a>
            <article class="card wishlist-song-detail" data-testid="wishlist-song-detail">
                <header class="wishlist-detail-header">
                    <div>
                        <h1>{move || item.get().title}</h1>
                        <Show when=move || item.get().artist.is_some()>
                            <p class="wishlist-artist">{move || item.get().artist}</p>
                        </Show>
                    </div>
                    <Show when=move || can_edit>
                        <button
                            class="btn btn-primary btn-sm"
                            type="button"
                            on:click=move |_| editing.set(true)
                            disabled=move || edit_pending.get()
                            data-testid="wishlist-detail-edit"
                        >
                            {move || tr!("wishlist-edit")}
                        </button>
                    </Show>
                </header>
                <div class="wishlist-song-detail-meta">
                    <Show when=move || item.get().link.is_some()>
                        <a class="btn btn-ghost btn-sm" href=move || item.get().link target="_blank" rel="noopener noreferrer">
                            {move || item.get().link_title.clone().unwrap_or_else(|| tr!("wishlist-open-link").to_string())}
                        </a>
                    </Show>
                    <Show when=move || item.get().tempo.is_some()>
                        <span class="wishlist-badge wishlist-music-detail">
                            {move || tr!("wishlist-tempo-badge", {"tempo" => item.get().tempo.unwrap_or_default().to_string()})}
                        </span>
                    </Show>
                    <Show when=move || item.get().musical_key.is_some()>
                        <span class="wishlist-badge wishlist-music-detail">{move || item.get().musical_key}</span>
                    </Show>
                    <SongMetadataBadges assignment=metadata/>
                </div>
            </article>
            <Show when=move || editing.get()>
                <EditSongForm
                    edit_pending
                    editing
                    confirm_delete
                    item
                    current_member=member.clone()
                    on_updated
                    page_mode=true
                />
            </Show>
            <Show when=move || confirm_delete.get()>
                <PopupModal data_testid="edit-song-form">
                    <DeleteConfirmationForm
                        item_id=id
                        item_name=item.get().title
                        confirm_delete
                        on_deleted
                    />
                </PopupModal>
            </Show>
            <Show when=move || item.get().medley_id.is_none()>
                <section class="card wishlist-create-medley-from-song">
                    <h2>{move || tr!("wishlist-create-medley-from-song")}</h2>
                    <Show
                        when=move || !start_medley.get()
                        fallback=move || view! {
                            <label class="field">
                                <span class="field-label">{move || tr!("wishlist-medley-name")}</span>
                                <input
                                    class="input"
                                    maxlength="120"
                                    prop:value=move || medley_name.get()
                                    on:input=move |event| medley_name.set(event_target_value(&event))
                                    disabled=move || medley_pending.get()
                                    data-testid="medley-name-input"
                                />
                            </label>
                            <p class="muted">{move || tr!("wishlist-medley-source-song", {"name" => item.get().title})}</p>
                            <WishlistSongPicker
                                candidates
                                selected_ids
                                disabled=Signal::derive(move || medley_pending.get())
                            />
                            <Show when=move || medley_error.get().is_some()>
                                <p class="form-error" role="alert">{move || medley_error.get().unwrap_or_default()}</p>
                            </Show>
                            <div class="form-actions">
                                <button
                                    class="btn btn-primary btn-sm"
                                    type="button"
                                    on:click=move |_| create_medley.run(())
                                    disabled=move || medley_pending.get() || selected_ids.get().len() < 2 || medley_name.get().trim().is_empty()
                                    data-testid="save-medley"
                                >
                                    {move || if medley_pending.get() { tr!("wishlist-medley-saving") } else { tr!("wishlist-medley-create") }}
                                </button>
                                <button
                                    class="btn btn-ghost btn-sm"
                                    type="button"
                                    on:click=move |_| start_medley.set(false)
                                    disabled=move || medley_pending.get()
                                    data-testid="cancel-medley"
                                >
                                    {move || tr!("admin-cancel")}
                                </button>
                            </div>
                        }
                    >
                        <button
                            class="btn btn-secondary btn-sm"
                            type="button"
                            on:click=move |_| {
                                selected_ids.set(vec![id]);
                                medley_name.set(String::new());
                                medley_error.set(None);
                                start_medley.set(true);
                            }
                            data-testid="wishlist-create-medley-from-song"
                        >
                            {move || tr!("wishlist-create-medley-from-song")}
                        </button>
                    </Show>
                </section>
            </Show>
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
