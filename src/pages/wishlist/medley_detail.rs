use super::{
    api::wishlist_disband_medley,
    api::wishlist_move_medley_to_program,
    detail_chrome::{
        ConfirmDeleteDialog, MoveToProgramButton, WishlistDiscussionPanel, WishlistPdfPanel,
        member_initial,
    },
    medley_detail_parts::{MedleyLabelsPanel, MedleySongEntry, MedleyTitleEditor},
    medley_editor::MedleySongsEditor,
    song_category::MedleyCategoryField,
};
use crate::{
    components::icons::EditIconButton,
    models::{Member, MemberRole, WishlistFeedback, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

pub(super) fn medley_songs(items: &[WishlistItem], medley_id: uuid::Uuid) -> Vec<WishlistItem> {
    let mut songs: Vec<_> = items
        .iter()
        .filter(|item| item.medley_id == Some(medley_id))
        .cloned()
        .collect();
    songs.sort_by_key(|item| item.medley_position);
    songs
}

#[component]
pub(super) fn WishlistMedleyDetail(
    id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    member: Member,
    in_program: bool,
) -> impl IntoView {
    let songs = Memo::new(move |_| medley_songs(&items.get(), id));
    let medley_name = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default()
    });
    let created_by = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_created_by.clone())
    });
    let can_edit = member.role == MemberRole::Admin
        || songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by_id)
            == Some(member.id);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let editing_name = RwSignal::new(false);
    let editing_songs = RwSignal::new(false);
    let confirm_disband = RwSignal::new(false);
    let navigate = use_navigate();
    let member_store = StoredValue::new(member.clone());
    let discussion_initial = member_initial(&member.name);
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
            let return_to = if super::detail::detail_query() == "?from=plan" {
                "/plan".to_string()
            } else {
                "/".to_string()
            };
            leptos::task::spawn_local(async move {
                match wishlist_move_medley_to_program(id).await {
                    Ok(()) => navigate(&return_to, Default::default()),
                    Err(message) => move_error.set(Some(message.to_string())),
                }
                move_pending.set(false);
            });
        }
    });
    let disband = Callback::new({
        let navigate = navigate.clone();
        move |_: ()| {
            if pending.get() {
                return;
            }
            pending.set(true);
            error.set(None);
            let navigate = navigate.clone();
            let return_to = super::detail::detail_return().0;
            leptos::task::spawn_local(async move {
                match wishlist_disband_medley(id).await {
                    Ok(()) => navigate(&return_to, Default::default()),
                    Err(message) => error.set(Some(message.to_string())),
                }
                pending.set(false);
            });
        }
    });

    view! {
        <a class="wishlist-detail-back" href=super::detail::detail_return().0 data-testid="wishlist-detail-back">{super::detail::detail_return().1}</a>
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
        <header class="wishlist-issue-heading">
            <div class="wishlist-issue-state-line">
                <span class="wishlist-issue-state" data-testid="wishlist-issue-open">
                    <span aria-hidden="true"></span>
                    {move || tr!("wishlist-issue-open")}
                </span>
                <Show when=move || created_by.get().is_some()>
                    <span>{move || tr!("wishlist-medley-created-by", {"name" => created_by.get().unwrap_or_default()})}</span>
                </Show>
            </div>
            <MedleyTitleEditor
                medley_id=id
                items
                name=medley_name
                editing=editing_name
                pending
            />
        </header>
        <div class="wishlist-issue-layout wishlist-medley-detail" data-testid="wishlist-medley-detail">
            <div class="wishlist-issue-main">
                <Show
                    when=move || editing_songs.get()
                    fallback=move || view! {
                        <section class="wishlist-issue-comment wishlist-medley-songs-panel" data-testid="wishlist-medley">
                            <header class="wishlist-issue-comment-header">
                                <strong>{move || tr!("wishlist-medley-songs-title")}</strong>
                                <Show when=move || !in_program>
                                    <EditIconButton
                                        label=Signal::derive(move || tr!("wishlist-medley-edit"))
                                        test_id="medley-edit-button"
                                        disabled=pending.into()
                                        on_click=Callback::new(move |_| editing_songs.set(true))
                                    />
                                </Show>
                            </header>
                            <div class="wishlist-issue-comment-body">
                                <ol class="wishlist-medley-songs">
                                    <For
                                        each=move || songs.get()
                                        key=|item| (item.id, item.medley_position)
                                        children=move |item| {
                                            view! {
                                                <MedleySongEntry
                                                    item
                                                    items
                                                    current_member=member_store.get_value()
                                                    on_feedback_changed
                                                    in_program
                                                />
                                            }
                                        }
                                    />
                                </ol>
                            </div>
                        </section>
                    }
                >
                    <MedleySongsEditor
                        medley_id=id
                        items
                        songs
                        pending
                        editing=editing_songs
                    />
                </Show>
                <WishlistDiscussionPanel initial=discussion_initial.clone()/>
            </div>
            <aside class="wishlist-issue-sidebar">
                <Show when=move || !in_program>
                    <MedleyCategoryField items medley_id=id pending/>
                </Show>
                <MedleyLabelsPanel items medley_id=id pending/>
                <WishlistPdfPanel />
                <Show when=move || !in_program>
                    <MoveToProgramButton
                        name=Signal::derive(move || medley_name.get())
                        is_medley=true
                        on_confirm=move_to_program
                        pending=move_pending
                        error=move_error
                    />
                </Show>
                <Show when=move || can_edit && !in_program>
                    <section class="wishlist-issue-sidebar-section wishlist-delete-panel">
                        <button
                            class="btn btn-ghost btn-danger btn-sm wishlist-delete-button"
                            type="button"
                            data-testid="medley-delete-button"
                            on:click=move |_| confirm_disband.set(true)
                            disabled=move || pending.get()
                        >
                            {move || tr!("wishlist-medley-disband")}
                        </button>
                    </section>
                </Show>
            </aside>
        </div>
        <Show when=move || confirm_disband.get()>
            <ConfirmDeleteDialog
                popup_test_id="medley-delete-confirmation"
                dialog_test_id="medley-delete-confirmation-dialog"
                title=Signal::derive(move || tr!("wishlist-medley-disband-title").to_string())
                message=Signal::derive(move || {
                    tr!("wishlist-medley-disband-confirm", {"name" => medley_name.get()}).to_string()
                })
                confirm_label=Signal::derive(move || tr!("wishlist-medley-disband").to_string())
                confirm_test_id="medley-confirm-delete-button"
                cancel_test_id="medley-cancel-delete-button"
                pending=pending.into()
                error=error.into()
                on_confirm=disband
                on_cancel=Callback::new(move |_| confirm_disband.set(false))
            />
        </Show>
    }
}

pub(super) fn medley_error_message(message: impl ToString) -> String {
    let message = message.to_string();
    if message.contains("A medley with this name already exists") {
        tr!("wishlist-duplicate-medley")
    } else {
        message
    }
}

pub(super) fn medley_name_taken(
    items: &[WishlistItem],
    name: &str,
    except_id: Option<uuid::Uuid>,
) -> bool {
    let name = name.trim();
    items.iter().any(|item| {
        item.medley_id != except_id
            && item
                .medley_name
                .as_deref()
                .is_some_and(|existing| existing.trim().eq_ignore_ascii_case(name))
    })
}
