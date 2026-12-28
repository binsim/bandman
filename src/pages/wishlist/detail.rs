use super::{
    api::wishlist_move_to_program,
    api::{wishlist_create_medley, wishlist_detail_list},
    detail_chrome::{
        MoveToProgramButton, WishlistDiscussionPanel, WishlistPdfPanel, member_initial,
    },
    labels_panel::WishlistLabelsPanel,
    medley::WishlistSongPicker,
    medley_detail::{WishlistMedleyDetail, medley_error_message, medley_name_taken},
    modify_song::{DeleteConfirmationForm, wishlist_update_song_labels},
    song_category::SongCategoryField,
    song_information::SongInformationPanel,
    song_title_edit::SongTitleEditor,
    wishlist_feedback_form::WishlistFeedbackControl,
};
use crate::models::{Member, MemberRole, WishlistData, WishlistItem};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};

/// Where the back link, delete, and disband should return to.
pub(super) fn detail_return() -> (String, String) {
    let from = use_query_map().with(|query| query.get("from").map(|value| value.to_string()));
    match from.as_deref() {
        Some("plan") => ("/plan".to_string(), tr!("plan-back").to_string()),
        Some("program") => ("/".to_string(), tr!("program-back").to_string()),
        _ => (
            "/wishlist".to_string(),
            tr!("wishlist-back-to-board").to_string(),
        ),
    }
}

pub(super) fn program_return_path() -> String {
    if detail_query() == "?from=plan" {
        "/plan".to_string()
    } else {
        "/".to_string()
    }
}

pub(super) fn detail_query() -> String {
    let from = use_query_map().with(|query| query.get("from").map(|value| value.to_string()));
    match from.as_deref() {
        Some("plan") => "?from=plan".to_string(),
        Some("program") => "?from=program".to_string(),
        _ => String::new(),
    }
}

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
    let wishlist = Resource::new(|| (), |_| async move { wishlist_detail_list().await });

    view! {
        <div class="wishlist-detail-page">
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
                        <a class="btn btn-primary" href={
                            let path = leptos_router::hooks::use_location().pathname;
                            move || crate::auth::login_href(&path.get())
                        }>{move || tr!("nav-login")}</a>
                    }.into_any(),
                }}
            </Suspense>
        </div>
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
    let navigate = use_navigate();

    let on_updated = Callback::new(move |updated: WishlistItem| {
        items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == updated.id) {
                *item = updated;
            }
        });
    });
    let return_to = detail_return().0;
    let on_deleted = Callback::new({
        let navigate = navigate.clone();
        let return_to = return_to.clone();
        move |_: uuid::Uuid| {
            navigate(&return_to, Default::default());
        }
    });
    let feedback_member_id = member.id;
    let on_feedback_changed = Callback::new(
        move |(item_id, feedback): (uuid::Uuid, Option<crate::models::WishlistFeedback>)| {
            items.update(|items| {
                if let Some(item) = items.iter_mut().find(|item| item.id == item_id) {
                    item.feedback
                        .retain(|entry| entry.member_id != feedback_member_id);
                    if let Some(feedback) = feedback {
                        item.feedback.push(feedback);
                    }
                }
            });
        },
    );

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
            let in_program = items
                .get_untracked()
                .iter()
                .any(|item| item.medley_id == Some(medley_id) && item.program_position.is_some());
            view! { <WishlistMedleyDetail id=medley_id items member in_program/> }.into_any()
        }
    } else {
        let Some(initial_item) = items.get_untracked().into_iter().find(|item| item.id == id)
        else {
            return view! {
                <p class="from-error" role="alert">{move || tr!("wishlist-detail-not-found")}</p>
            }
            .into_any();
        };
        let in_program = initial_item.program_position.is_some();
        let item = RwSignal::new(initial_item);
        let label_ids = RwSignal::new(
            item.get_untracked()
                .labels
                .iter()
                .map(|label| label.id)
                .collect(),
        );
        let can_edit = member.role == MemberRole::Admin
            || item.get_untracked().proposed_by_id == Some(member.id)
            || item.get_untracked().plan_only;
        let editing = RwSignal::new(false);
        let edit_pending = RwSignal::new(false);
        let label_save_pending = RwSignal::new(false);
        let label_save_error = RwSignal::new(Option::<String>::None);
        let confirm_delete = RwSignal::new(false);
        let start_medley = RwSignal::new(false);
        let medley_name = RwSignal::new(String::new());
        let selected_ids = RwSignal::new(vec![id]);
        let medley_pending = RwSignal::new(false);
        let medley_error = RwSignal::new(Option::<String>::None);
        let candidates = Memo::new(move |_| {
            items
                .get()
                .into_iter()
                .filter(|candidate| {
                    candidate.medley_id.is_none()
                        && candidate.id != id
                        && candidate.program_position.is_none()
                        && !candidate.plan_only
                })
                .collect::<Vec<_>>()
        });
        let create_medley = Callback::new({
            let navigate = navigate.clone();
            move |_| {
                if medley_pending.get() {
                    return;
                }
                let ids = selected_ids.get();
                let name = medley_name.get();
                if medley_name_taken(&items.get_untracked(), &name, None) {
                    medley_error.set(Some(tr!("wishlist-duplicate-medley")));
                    return;
                }
                medley_pending.set(true);
                medley_error.set(None);
                let category_id = item
                    .get()
                    .song_category
                    .as_ref()
                    .map(|category| category.id);
                let navigate = navigate.clone();
                let query = detail_query();
                leptos::task::spawn_local(async move {
                    match wishlist_create_medley(ids, name, category_id).await {
                        Ok(medley_id) => navigate(
                            &format!("/wishlist/medley/{medley_id}{query}"),
                            Default::default(),
                        ),
                        Err(message) => medley_error.set(Some(medley_error_message(message))),
                    }
                    medley_pending.set(false);
                });
            }
        });
        let on_labels_saved = on_updated;
        let save_labels = Callback::new(move |selected_label_ids: Vec<uuid::Uuid>| {
            if edit_pending.get_untracked() {
                label_ids.set(
                    item.get_untracked()
                        .labels
                        .iter()
                        .map(|label| label.id)
                        .collect(),
                );
                label_save_error.set(Some(tr!("wishlist-label-save-pending")));
                return;
            }
            edit_pending.set(true);
            label_save_pending.set(true);
            label_save_error.set(None);
            leptos::task::spawn_local(async move {
                match wishlist_update_song_labels(id, Some(selected_label_ids)).await {
                    Ok(assignment) => {
                        let mut updated = item.get_untracked();
                        updated.song_category = assignment.category;
                        updated.labels = assignment.labels;
                        label_ids.set(updated.labels.iter().map(|label| label.id).collect());
                        item.set(updated.clone());
                        on_labels_saved.run(updated);
                    }
                    Err(message) => {
                        label_ids.set(
                            item.get_untracked()
                                .labels
                                .iter()
                                .map(|label| label.id)
                                .collect(),
                        );
                        label_save_error.set(Some(message.to_string()));
                    }
                }
                label_save_pending.set(false);
                edit_pending.set(false);
            });
        });
        let discussion_initial = member_initial(&member.name);
        let reviews_member = member.clone();
        let move_pending = RwSignal::new(false);
        let move_error = RwSignal::new(Option::<String>::None);
        let move_to_program = Callback::new({
            let navigate = navigate.clone();
            move |_: ()| {
                if move_pending.get_untracked() {
                    return;
                }
                move_pending.set(true);
                move_error.set(None);
                let navigate = navigate.clone();
                let return_to = program_return_path();
                leptos::task::spawn_local(async move {
                    match wishlist_move_to_program(id).await {
                        Ok(()) => navigate(&return_to, Default::default()),
                        Err(message) => move_error.set(Some(message.to_string())),
                    }
                    move_pending.set(false);
                });
            }
        });
        let (back_href, back_label) = detail_return();
        view! {
            <a class="wishlist-detail-back" href=back_href data-testid="wishlist-detail-back">{back_label}</a>
            <header class="wishlist-issue-heading">
                <div class="wishlist-issue-state-line">
                    <span class="wishlist-issue-state" data-testid="wishlist-issue-open">
                        <span aria-hidden="true"></span>
                        {move || tr!("wishlist-issue-open")}
                    </span>
                    <span>{move || tr!("wishlist-proposed-by", {"name" => item.get().proposed_by})}</span>
                </div>
                <SongTitleEditor item can_edit editing pending=edit_pending on_updated/>
            </header>
            <div class="wishlist-issue-layout" data-testid="wishlist-song-detail">
                <div class="wishlist-issue-main">
                    <WishlistDiscussionPanel initial=discussion_initial.clone()/>
                    <Show when=move || {
                        item.get().medley_id.is_none() && !in_program && !item.get().plan_only
                    }>
                        <section class="wishlist-create-medley-from-song">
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
                                    class="btn btn-ghost btn-sm"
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
                </div>
                <aside class="wishlist-issue-sidebar">
                    <Show when=move || !in_program>
                        <SongCategoryField item pending=edit_pending on_updated/>
                    </Show>
                    <SongInformationPanel item can_edit pending=edit_pending on_updated/>
                    <Show when=move || !in_program>
                        <section class="wishlist-issue-sidebar-section" data-testid="wishlist-reviews-panel">
                            <header>
                                <h2>{move || tr!("wishlist-reviews-title")}</h2>
                            </header>
                            <WishlistFeedbackControl
                                item
                                current_member=reviews_member.clone()
                                on_feedback_changed
                            />
                        </section>
                    </Show>
                    <WishlistLabelsPanel
                        selected_ids=label_ids
                        pending=edit_pending
                        save_pending=label_save_pending
                        save_error=label_save_error
                        on_change=save_labels
                    />
                    <WishlistPdfPanel />
                    <Show when=move || {
                        item.get().medley_id.is_none() && !in_program && !item.get().plan_only
                    }>
                        <MoveToProgramButton
                            name=Signal::derive(move || item.get().title)
                            is_medley=false
                            on_confirm=move_to_program
                            pending=move_pending
                            error=move_error
                        />
                    </Show>
                    <Show when=move || can_edit>
                        <section class="wishlist-issue-sidebar-section wishlist-delete-panel">
                            <button
                                class="btn btn-ghost btn-danger btn-sm wishlist-delete-button"
                                type="button"
                                data-testid="wishlist-delete"
                                on:click=move |_| confirm_delete.set(true)
                            >
                                {move || tr!("wishlist-delete")}
                            </button>
                        </section>
                    </Show>
                </aside>
            </div>
            <Show when=move || confirm_delete.get()>
                <DeleteConfirmationForm
                    item_id=id
                    item_name=item.get().title
                    confirm_delete
                    on_deleted
                />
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
