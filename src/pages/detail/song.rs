use super::chrome::{
    ConfirmDeleteDialog, DiscussionPanel, MoveToProgramButton, PdfPanel, member_initial,
};
use super::feedback::FeedbackControl;
use super::labels::LabelsPanel;
use super::nav::{detail_query, detail_return, program_return_path};
use super::song_category::SongCategoryField;
use super::song_information::SongInformationPanel;
use super::song_title::SongTitleEditor;
use crate::models::{Member, MemberRole, WishlistFeedback, WishlistItem};
use crate::pages::wishlist::{
    api::{wishlist_create_medley, wishlist_move_to_program},
    medley::{WishlistSongPicker, medley_error_message, medley_name_taken},
    modify_song::{wishlist_delete, wishlist_update_song_labels},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[component]
pub(super) fn SongDetail(
    item: WishlistItem,
    items: RwSignal<Vec<WishlistItem>>,
    member: Member,
) -> impl IntoView {
    let id = item.id;
    let in_program = item.program_position.is_some();
    let item = RwSignal::new(item);
    let current_label_ids = move || {
        item.get_untracked()
            .labels
            .iter()
            .map(|label| label.id)
            .collect::<Vec<_>>()
    };
    let label_ids = RwSignal::new(current_label_ids());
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
    let navigate = use_navigate();
    let on_updated = Callback::new(move |updated: WishlistItem| {
        items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == updated.id) {
                *item = updated;
            }
        });
    });
    let (back_href, back_label) = detail_return();
    let on_deleted = Callback::new({
        let navigate = navigate.clone();
        let return_to = back_href.clone();
        move |_: uuid::Uuid| {
            navigate(&return_to, Default::default());
        }
    });
    let feedback_member_id = member.id;
    let on_feedback_changed = Callback::new(
        move |(item_id, feedback): (uuid::Uuid, Option<WishlistFeedback>)| {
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
                    Ok(medley_id) => {
                        navigate(&format!("/medley/{medley_id}{query}"), Default::default())
                    }
                    Err(message) => medley_error.set(Some(medley_error_message(message))),
                }
                medley_pending.set(false);
            });
        }
    });
    let save_labels = Callback::new(move |selected_label_ids: Vec<uuid::Uuid>| {
        if edit_pending.get_untracked() {
            label_ids.set(current_label_ids());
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
                    on_updated.run(updated);
                }
                Err(message) => {
                    label_ids.set(current_label_ids());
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
    let delete_pending = RwSignal::new(false);
    let delete_error = RwSignal::new(Option::<String>::None);
    let delete_song = Callback::new(move |_| {
        delete_pending.set(true);
        delete_error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_delete(id).await {
                Ok(()) => on_deleted.run(id),
                Err(message) => delete_error.set(Some(message.to_string())),
            }
            confirm_delete.set(false);
            delete_pending.set(false);
        });
    });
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
                <DiscussionPanel initial=discussion_initial.clone()/>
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
                        <FeedbackControl
                            item
                            current_member=reviews_member.clone()
                            on_feedback_changed
                        />
                    </section>
                </Show>
                <LabelsPanel
                    selected_ids=label_ids
                    pending=edit_pending
                    save_pending=label_save_pending
                    save_error=label_save_error
                    on_change=save_labels
                />
                <PdfPanel />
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
            {move || {
                if item.get().plan_only {
                    view! {
                        <crate::pages::plan::PlanOnlySongDelete
                            item_id=id
                            name=Signal::derive(move || item.get().title)
                            on_cancel=Callback::new(move |_| confirm_delete.set(false))
                            on_done=Callback::new(move |_| on_deleted.run(id))
                        />
                    }
                    .into_any()
                } else {
                    view! {
                        <ConfirmDeleteDialog
                            popup_test_id="edit-song-form"
                            dialog_test_id="delete-confirmation-popup"
                            title=Signal::derive(move || tr!("wishlist-delete-title").to_string())
                            message=Signal::derive(move || {
                                tr!("wishlist-confirm-delete", {"name" => item.get().title}).to_string()
                            })
                            confirm_label=Signal::derive(move || {
                                if delete_pending.get() {
                                    tr!("wishlist-deleting").to_string()
                                } else {
                                    tr!("wishlist-delete").to_string()
                                }
                            })
                            confirm_test_id="wishlist-confirm-delete"
                            cancel_test_id="wishlist-cancel-delete"
                            pending=delete_pending.into()
                            error=delete_error.into()
                            on_confirm=delete_song
                            on_cancel=Callback::new(move |_| confirm_delete.set(false))
                        />
                    }
                    .into_any()
                }
            }}
        </Show>
    }
}
