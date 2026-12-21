use super::{
    api::{
        wishlist_create_medley, wishlist_disband_medley, wishlist_list, wishlist_move_medley_item,
        wishlist_remove_medley_item,
    },
    listing::PointerDragState,
    medley::{WishlistMedley, WishlistSongPicker},
    modify_song::{DeleteConfirmationForm, wishlist_update_song_labels},
    song_category::SongCategoryField,
    song_information::SongInformationPanel,
    song_title_edit::SongTitleEditor,
    wishlist_feedback_form::WishlistFeedbackControl,
};
use crate::{
    components::{
        label_picker::{LabelOption, LabelPicker, LabelPills},
        layout::PopupModal,
    },
    models::{Member, MemberRole, SongMetadataOptions, WishlistData, WishlistItem},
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
                    on_feedback_changed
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
        let label_ids = RwSignal::new(
            item.get_untracked()
                .labels
                .iter()
                .map(|label| label.id)
                .collect(),
        );
        let can_edit = member.role == MemberRole::Admin
            || item.get_untracked().proposed_by_id == Some(member.id);
        let editing = RwSignal::new(false);
        let edit_pending = RwSignal::new(false);
        let label_save_pending = RwSignal::new(false);
        let label_save_error = RwSignal::new(Option::<String>::None);
        let label_picker_open = RwSignal::new(false);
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
        let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
        let label_options = Signal::derive(move || {
            metadata_options
                .get()
                .labels
                .into_iter()
                .map(|label| LabelOption {
                    id: label.id,
                    name: label.name,
                    color: label.color,
                })
                .collect::<Vec<_>>()
        });
        let selected_label_pills = Signal::derive(move || {
            item.get()
                .labels
                .into_iter()
                .map(|label| LabelOption {
                    id: label.id,
                    name: label.name,
                    color: label.color,
                })
                .collect::<Vec<_>>()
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
        let discussion_initial = member
            .name
            .chars()
            .next()
            .unwrap_or('B')
            .to_uppercase()
            .to_string();
        let reviews_member = member.clone();
        view! {
            <a class="wishlist-detail-back" href="/wishlist">{move || tr!("wishlist-back-to-board")}</a>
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
                    <div class="wishlist-issue-timeline-row">
                        <span class="wishlist-issue-avatar wishlist-issue-timeline-avatar" aria-hidden="true">
                            {move || discussion_initial.clone()}
                        </span>
                        <section class="wishlist-issue-comment wishlist-discussion-panel" data-testid="wishlist-discussion-panel">
                            <header class="wishlist-issue-comment-header">
                                <strong>{move || tr!("wishlist-discussion-title")}</strong>
                            </header>
                            <div class="wishlist-issue-comment-body">
                                <p class="muted">{move || tr!("wishlist-discussion-unavailable")}</p>
                            </div>
                        </section>
                    </div>
                    <Show when=move || item.get().medley_id.is_none()>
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
                    <SongCategoryField item pending=edit_pending on_updated/>
                    <SongInformationPanel item can_edit pending=edit_pending on_updated/>
                    <section class="wishlist-issue-sidebar-section" data-testid="wishlist-reviews-panel">
                        <header>
                            <h2>{move || tr!("wishlist-reviews-title")}</h2>
                        </header>
                        <WishlistFeedbackControl
                            item
                            current_member=reviews_member.clone()
                            on_feedback_changed
                            inline=true
                        />
                    </section>
                    <section
                        class="wishlist-issue-sidebar-section wishlist-song-labels-panel"
                        data-testid="wishlist-song-labels-panel"
                        aria-busy=move || label_save_pending.get().to_string()
                    >
                        <header>
                            <h2>{move || tr!("wishlist-labels")}</h2>
                            <Show when=move || can_edit>
                                <button
                                    class="wishlist-icon-button label-picker-trigger"
                                    type="button"
                                    aria-haspopup="dialog"
                                    aria-expanded=move || label_picker_open.get().to_string()
                                    aria-label=move || tr!("wishlist-labels-edit")
                                    title=move || tr!("wishlist-labels-edit")
                                    disabled=move || edit_pending.get() || label_options.get().is_empty()
                                    data-testid="wishlist-label-picker-open"
                                    on:click=move |_| label_picker_open.update(|open| *open = !*open)
                                >
                                    <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                        <circle cx="12" cy="12" r="3"/>
                                        <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9c.3.6.9 1 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z"/>
                                    </svg>
                                </button>
                            </Show>
                        </header>
                        <Show when=move || can_edit fallback=move || view! { <LabelPills labels=selected_label_pills/> }>
                            <LabelPicker
                                labels=label_options
                                selected_ids=label_ids
                                disabled=Signal::derive(move || edit_pending.get())
                                on_change=save_labels
                                open=label_picker_open
                            />
                        </Show>
                        <Show when=move || label_save_pending.get()>
                            <p class="muted">{move || tr!("wishlist-labels-saving")}</p>
                        </Show>
                        <Show when=move || label_save_error.get().is_some()>
                            <p class="form-error" role="alert">{move || label_save_error.get().unwrap_or_default()}</p>
                        </Show>
                    </section>
                    <section class="wishlist-issue-sidebar-section wishlist-pdf-panel" data-testid="wishlist-pdf-panel">
                        <header>
                            <h2>{move || tr!("wishlist-pdf-title")}</h2>
                        </header>
                        <p class="muted">{move || tr!("wishlist-pdf-unavailable")}</p>
                    </section>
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
                <PopupModal data_testid="edit-song-form">
                    <DeleteConfirmationForm
                        item_id=id
                        item_name=item.get().title
                        confirm_delete
                        on_deleted
                    />
                </PopupModal>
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
