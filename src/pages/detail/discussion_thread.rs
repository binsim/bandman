use super::chrome::{member_avatar_style, member_initial};
use super::discussion::CommentForm;
use super::discussion_api::{
    wishlist_delete_comment, wishlist_edit_comment, wishlist_set_thread_resolved,
};
use crate::components::icons::{CheckIcon, ChevronDownIcon, EditIcon, TrashIcon};
use crate::models::{DiscussionComment, Member, MemberRole, WishlistStatus};
use leptos::prelude::*;
use leptos_fluent::tr;
use std::collections::HashSet;

#[component]
pub(super) fn CommentThread(
    comment: DiscussionComment,
    replies: Vec<DiscussionComment>,
    member: Member,
    reload: RwSignal<u32>,
    expanded_threads: RwSignal<HashSet<uuid::Uuid>>,
    collapsed_threads: RwSignal<HashSet<uuid::Uuid>>,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
) -> impl IntoView {
    let comment_id = comment.id;
    let initial = member_initial(&comment.author_name);
    let avatar_style = member_avatar_style(&comment.author_name);
    let deleted = comment.deleted;
    let is_thread = comment.thread || !replies.is_empty();
    let resolved = comment.resolved;
    let has_replies = !replies.is_empty();
    let member_name = member.name.clone();
    let reply_count = replies.len();
    let last_reply_name = StoredValue::new(
        replies
            .last()
            .map(|reply| reply.author_name.clone())
            .unwrap_or_default(),
    );
    let reply_avatars = StoredValue::new(reply_avatars(&replies));
    let replies_open = move || {
        if resolved {
            expanded_threads.get().contains(&comment_id)
        } else {
            !collapsed_threads.get().contains(&comment_id)
        }
    };
    let reply_open = RwSignal::new(false);
    let resolve_pending = RwSignal::new(false);
    let resolve_error = RwSignal::new(Option::<String>::None);
    let set_resolved = move |_| {
        if resolve_pending.get() {
            return;
        }
        resolve_pending.set(true);
        resolve_error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_set_thread_resolved(comment_id, true).await {
                Ok(()) => {
                    expanded_threads.update(|ids| {
                        ids.remove(&comment_id);
                    });
                    reload.update(|value| *value += 1);
                }
                Err(message) => resolve_error.set(Some(message.to_string())),
            }
            resolve_pending.set(false);
        });
    };

    view! {
        <div
            class="wishlist-issue-timeline-row"
            data-testid=if is_thread { "wishlist-discussion-thread" } else { "wishlist-discussion-comment" }
            data-open-thread=if is_thread && !resolved { "true" } else { "false" }
        >
            <span class="wishlist-issue-avatar" style=avatar_style aria-hidden="true">{initial}</span>
            <article
                class="wishlist-issue-comment"
                class:wishlist-discussion-thread=is_thread
                class:is-resolved=resolved
            >
                <div class="wishlist-discussion-note">
                    <CommentBody
                        comment
                        member=member.clone()
                        reload
                        resolved=is_thread && resolved
                        can_resolve=is_thread && !resolved && !deleted
                        resolve_pending
                        on_resolve=Callback::new(move |_| set_resolved(()))
                    />
                </div>
                <Show when=move || has_replies>
                    <button
                        class="wishlist-discussion-replies-toggle"
                        class:is-open=move || replies_open()
                        type="button"
                        aria-expanded=move || replies_open().to_string()
                        data-testid="wishlist-discussion-replies-toggle"
                        on:click=move |_| {
                            if resolved {
                                expanded_threads.update(|ids| {
                                    if ids.contains(&comment_id) {
                                        ids.remove(&comment_id);
                                    } else {
                                        ids.insert(comment_id);
                                    }
                                });
                            } else {
                                collapsed_threads.update(|ids| {
                                    if ids.contains(&comment_id) {
                                        ids.remove(&comment_id);
                                    } else {
                                        ids.insert(comment_id);
                                    }
                                });
                            }
                        }
                    >
                        <ChevronDownIcon/>
                        <Show
                            when=move || replies_open()
                            fallback=move || view! {
                                <span class="wishlist-discussion-replies-toggle-avatars" aria-hidden="true">
                                    {reply_avatars.get_value().into_iter().map(|(name, initial)| view! {
                                        <span class="wishlist-issue-avatar" style=member_avatar_style(&name)>{initial}</span>
                                    }).collect_view()}
                                </span>
                                <span class="wishlist-discussion-replies-count">{replies_label(reply_count)}</span>
                                <span>{tr!("wishlist-thread-last-reply", {"name" => last_reply_name.get_value()})}</span>
                            }
                        >
                            {move || tr!("wishlist-thread-collapse-replies")}
                        </Show>
                    </button>
                </Show>
                <Show when=move || has_replies && replies_open()>
                    <div class="wishlist-discussion-replies">
                        {replies.clone().into_iter().map(|reply| {
                            view! {
                                <div class="wishlist-discussion-note wishlist-discussion-reply" data-testid="wishlist-discussion-comment">
                                    <CommentBody comment=reply member=member.clone() reload nested=true/>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </Show>
                <Show when=move || !is_thread && !deleted && !reply_open.get()>
                    <div class="wishlist-discussion-comment-reply-action">
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            data-testid="wishlist-comment-reply-open"
                            on:click=move |_| reply_open.set(true)
                        >
                            {move || tr!("wishlist-comment-reply")}
                        </button>
                    </div>
                </Show>
                <Show when=move || {
                    !deleted
                        && ((!is_thread && reply_open.get())
                            || (is_thread && (replies_open() || !has_replies)))
                }>
                    <ReplyBox
                        comment_id
                        reload
                        member_name=member_name.clone()
                        expanded_threads
                        show_resolve=is_thread && !resolved
                        resolved
                        collapsed_threads
                        status
                        in_program
                        plan_only
                        on_status
                    />
                </Show>
                <Show when=move || resolve_error.get().is_some()>
                    <p class="form-error" role="alert">{move || resolve_error.get().unwrap_or_default()}</p>
                </Show>
            </article>
        </div>
    }
}

fn replies_label(count: usize) -> String {
    if count == 1 {
        tr!("wishlist-thread-reply-one").to_string()
    } else {
        tr!("wishlist-thread-replies", {"count" => count.to_string()}).to_string()
    }
}

fn reply_avatars(replies: &[DiscussionComment]) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    replies
        .iter()
        .filter(|&reply| seen.insert(reply.author_name.clone()))
        .map(|reply| {
            (
                reply.author_name.clone(),
                member_initial(&reply.author_name),
            )
        })
        .take(3)
        .collect()
}

#[component]
fn CommentBody(
    comment: DiscussionComment,
    member: Member,
    reload: RwSignal<u32>,
    #[prop(optional)] resolved: bool,
    #[prop(optional)] nested: bool,
    #[prop(optional)] can_resolve: bool,
    #[prop(optional)] resolve_pending: Option<RwSignal<bool>>,
    #[prop(optional)] on_resolve: Option<Callback<()>>,
) -> impl IntoView {
    let comment_id = comment.id;
    let author = comment.author_name.clone();
    let initial = member_initial(&author);
    let avatar_style = member_avatar_style(&author);
    let when = comment.created_at.format("%d.%m.%Y, %H:%M").to_string();
    let html = comment.html.clone();
    let deleted = comment.deleted;
    let can_edit = comment.author_id == Some(member.id) && !deleted;
    let can_delete =
        (comment.author_id == Some(member.id) || member.role == MemberRole::Admin) && !deleted;
    let editing = RwSignal::new(false);
    let draft = RwSignal::new(comment.body.clone());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let attachments = comment.attachments.clone();

    view! {
        <div class="wishlist-discussion-comment-body" class:is-nested=nested>
                <Show when=move || nested>
                    <span class="wishlist-issue-avatar" style=avatar_style.clone() aria-hidden="true">{initial.clone()}</span>
                </Show>
                <div class="wishlist-discussion-comment-main">
                <header class="wishlist-issue-comment-header">
                    <strong>{author.clone()}</strong>
                    <span class="wishlist-discussion-comment-meta">
                        {move || format!("{} · {when}", tr!("wishlist-commented"))}
                    </span>
                    <Show when=move || resolved>
                        <span class="wishlist-discussion-thread-resolved">{move || tr!("wishlist-thread-resolved")}</span>
                    </Show>
                    <div class="wishlist-discussion-comment-actions">
                        <Show when=move || can_resolve>
                            <button
                                class="wishlist-icon-button"
                                type="button"
                                aria-label=move || tr!("wishlist-thread-resolve")
                                title=move || tr!("wishlist-thread-resolve")
                                data-testid="wishlist-thread-resolve"
                                disabled=move || resolve_pending.is_some_and(|pending| pending.get())
                                on:click=move |_| {
                                    if let Some(on_resolve) = on_resolve {
                                        on_resolve.run(());
                                    }
                                }
                            >
                                <CheckIcon/>
                            </button>
                        </Show>
                        <Show when=move || can_edit>
                            <button
                                class="wishlist-icon-button"
                                type="button"
                                aria-label=move || tr!("wishlist-edit")
                                title=move || tr!("wishlist-edit")
                                data-testid="wishlist-comment-edit"
                                on:click=move |_| editing.set(true)
                            >
                                <EditIcon/>
                            </button>
                        </Show>
                        <Show when=move || can_delete>
                            <button
                                class="wishlist-icon-button is-danger"
                                type="button"
                                aria-label=move || tr!("wishlist-delete")
                                title=move || tr!("wishlist-delete")
                                data-testid="wishlist-comment-delete"
                                disabled=move || pending.get()
                                on:click=move |_| {
                                    pending.set(true);
                                    leptos::task::spawn_local(async move {
                                        match wishlist_delete_comment(comment_id).await {
                                            Ok(()) => reload.update(|value| *value += 1),
                                            Err(message) => error.set(Some(message.to_string())),
                                        }
                                        pending.set(false);
                                    });
                                }
                            >
                                <TrashIcon/>
                            </button>
                        </Show>
                    </div>
                </header>
                <Show
                    when=move || deleted
                    fallback=move || view! {
                        <Show
                            when=move || editing.get()
                            fallback={
                                let html = html.clone();
                                move || view! { <div class="wishlist-comment-body" inner_html=html.clone()></div> }
                            }
                        >
                            <textarea class="input" prop:value=move || draft.get()
                                on:input=move |event| draft.set(event_target_value(&event))
                                data-testid="wishlist-comment-edit-body"/>
                            <button class="btn btn-primary btn-sm" type="button" data-testid="wishlist-comment-save"
                                disabled=move || pending.get()
                                on:click=move |_| {
                                    pending.set(true);
                                    leptos::task::spawn_local(async move {
                                        match wishlist_edit_comment(comment_id, draft.get()).await {
                                            Ok(()) => {
                                                editing.set(false);
                                                reload.update(|value| *value += 1);
                                            }
                                            Err(message) => error.set(Some(message.to_string())),
                                        }
                                        pending.set(false);
                                    });
                                }>
                                {move || tr!("wishlist-comment-save")}
                            </button>
                        </Show>
                    }
                >
                    <p class="muted">{move || tr!("wishlist-comment-deleted")}</p>
                </Show>
                <ul class="wishlist-comment-attachments">
                    {attachments.into_iter().map(|file| {
                        let href = format!("/api/discussion/attachments/{}", file.id);
                        view! {
                            <li>
                                <a href=href data-testid="wishlist-comment-attachment">{file.file_name}</a>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
                </div>
        </div>
    }
}

#[component]
fn ReplyBox(
    comment_id: uuid::Uuid,
    reload: RwSignal<u32>,
    member_name: String,
    expanded_threads: RwSignal<HashSet<uuid::Uuid>>,
    collapsed_threads: RwSignal<HashSet<uuid::Uuid>>,
    #[prop(optional)] show_resolve: bool,
    #[prop(optional)] resolved: bool,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
) -> impl IntoView {
    view! {
        <CommentForm
            item_id=None
            medley_id=None
            parent_id=Some(comment_id)
            initial=member_initial(&member_name)
            avatar_style=member_avatar_style(&member_name)
            reload
            status
            in_program
            plan_only
            on_status
            show_resolve
            resolved
            on_success=Callback::new(move |_| {
                expanded_threads.update(|ids| {
                    ids.insert(comment_id);
                });
                collapsed_threads.update(|ids| {
                    ids.remove(&comment_id);
                });
            })
        />
    }
}
