use super::chrome::MoveToProgramButton;
use super::description::RevisionHistory;
#[cfg(feature = "hydrate")]
use super::heading::OpenThreadCount;
use super::heading::StatusBadge;
use crate::components::avatar::member_avatar;
use crate::components::confirm_dialog::ConfirmDeleteDialog;
use crate::components::icons::{
    CheckIcon, ChevronDownIcon, CommentsIcon, DeleteIconButton, EditIconButton, LinkIcon,
    ReopenIcon,
};
use crate::components::split_button::{SplitAction, SplitButton};
use crate::models::{
    DiscussionComment, DiscussionEvent, DiscussionThread, LabelChange, Member, WishlistStatus,
    parse_label_changes,
};
use crate::pages::wishlist::api::wishlist_set_status;
use chrono::{DateTime, Datelike, Utc};
use leptos::prelude::*;
use leptos_fluent::{I18n, tr};
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};
use std::collections::HashSet;

#[component]
pub(super) fn DiscussionPanel(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    member: Member,
    items: RwSignal<Vec<crate::models::WishlistItem>>,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    can_change: Signal<bool>,
    on_status: Callback<WishlistStatus>,
    #[prop(optional)] finish_id: Option<uuid::Uuid>,
    #[prop(optional)] finish_name: Option<Signal<String>>,
    #[prop(optional)] finish_is_medley: bool,
    #[prop(optional)] create_medley_href: Option<String>,
    #[prop(optional, into)] show_finish: Signal<bool>,
) -> impl IntoView {
    let create_medley_href = StoredValue::new(create_medley_href);
    let reload = RwSignal::new(0u32);
    let primed = StoredValue::new(false);
    #[cfg(feature = "hydrate")]
    let stick_to_bottom = RwSignal::new(false);
    Effect::new(move |_| {
        items.track();
        if primed.get_value() {
            reload.update(|value| *value += 1);
        } else {
            primed.set_value(true);
        }
    });
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        if reload.get() > 0 {
            stick_to_bottom.set(page_is_near_bottom());
        }
    });
    let thread = Resource::new(
        move || reload.get(),
        move |_| async move { wishlist_discussion(item_id, medley_id).await },
    );
    let last_thread = RwSignal::new(None);
    Effect::new(move |_| {
        if let Some(value) = thread.get() {
            last_thread.set(Some(value));
        }
    });
    #[cfg(feature = "hydrate")]
    {
        let open_threads = expect_context::<OpenThreadCount>().0;
        Effect::new(move |_| {
            if let Some(Ok(value)) = thread.get() {
                open_threads.set(open_thread_count(&value));
            }
        });
        Effect::new(move |_| {
            if thread.get().is_some() && stick_to_bottom.get_untracked() {
                scroll_page_to_bottom();
                stick_to_bottom.set(false);
            }
        });
    }
    let member_store = StoredValue::new(member);
    let expanded_threads = RwSignal::new(HashSet::<uuid::Uuid>::new());
    let collapsed_threads = RwSignal::new(HashSet::<uuid::Uuid>::new());
    let expanded_gaps = RwSignal::new(HashSet::<uuid::Uuid>::new());
    // Read last_thread, not the discussion Resource. A Resource read outside
    // Transition can stall SSR of the song and medley pages.
    let open_threads = Signal::derive(move || {
        last_thread
            .get()
            .and_then(Result::ok)
            .map(|value| open_thread_count(&value))
            .unwrap_or(0)
    });
    let threads_loaded = Signal::derive(move || last_thread.get().is_some());
    view! {
        <section
            class="discussion"
            aria-label=move || tr!("wishlist-discussion-title")
            data-testid="wishlist-discussion-panel"
        >
            <div class="discussion-flow">
                <Transition fallback=|| view! { <p class="muted">{move || tr!("wishlist-loading")}</p> }>
                    {move || match thread.get().or_else(|| last_thread.get()) {
                        Some(Ok(thread)) => {
                            view! {
                                <DiscussionTimeline
                                    thread
                                    member=member_store.get_value()
                                    item_id
                                    medley_id
                                    reload
                                    expanded_threads
                                    collapsed_threads
                                    expanded_gaps
                                    status
                                    in_program
                                    plan_only
                                    on_status
                                />
                            }.into_any()
                        }
                        Some(Err(error)) => view! {
                            <p class="form-error" role="alert">{error.to_string()}</p>
                        }.into_any(),
                        None => ().into_any(),
                    }}
                </Transition>
                <CommentForm
                    item_id
                    medley_id
                    parent_id=None
                    author_name=member_store.get_value().name
                    reload
                    status
                    in_program
                    plan_only
                    can_change
                    on_status
                />
                <Show when=move || {
                    show_finish.get() && finish_id.is_some() && finish_name.is_some()
                }>
                    <FinishBar
                        id=finish_id.unwrap_or_default()
                        name=finish_name.unwrap_or_else(|| Signal::derive(String::new))
                        is_medley=finish_is_medley
                        medley_href=create_medley_href.get_value()
                        status
                        open_threads
                        threads_loaded
                    />
                </Show>
            </div>
        </section>
    }
}

#[component]
fn FinishBar(
    id: uuid::Uuid,
    name: Signal<String>,
    is_medley: bool,
    medley_href: Option<String>,
    status: Signal<WishlistStatus>,
    open_threads: Signal<usize>,
    threads_loaded: Signal<bool>,
) -> impl IntoView {
    let rejected = move || status.get() == WishlistStatus::Rejected;
    let finish_blocked =
        Signal::derive(move || !threads_loaded.get() || rejected() || open_threads.get() > 0);
    let finish_reason = Signal::derive(move || {
        if !threads_loaded.get() {
            None
        } else if rejected() {
            Some(tr!("wishlist-finish-blocked-rejected").to_string())
        } else if open_threads.get() > 0 {
            Some(tr!("wishlist-finish-blocked-threads").to_string())
        } else {
            None
        }
    });
    view! {
        <div class="discussion-finish" data-testid="wishlist-finish-bar">
            <Show when=move || finish_reason.get().is_some()>
                <span class="discussion-finish-reason" data-testid="wishlist-finish-blocked">
                    {move || finish_reason.get().unwrap_or_default()}
                </span>
            </Show>
            <MoveToProgramButton
                name
                is_medley
                id
                disabled=finish_blocked
                medley_href
            />
        </div>
    }
}

#[component]
fn DiscussionTimeline(
    thread: DiscussionThread,
    member: Member,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    reload: RwSignal<u32>,
    expanded_threads: RwSignal<HashSet<uuid::Uuid>>,
    collapsed_threads: RwSignal<HashSet<uuid::Uuid>>,
    expanded_gaps: RwSignal<HashSet<uuid::Uuid>>,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
) -> impl IntoView {
    let member = StoredValue::new(member);
    let mut replies = std::collections::HashMap::<uuid::Uuid, Vec<DiscussionComment>>::new();
    let mut comments = Vec::new();
    for comment in thread.comments {
        if let Some(parent_id) = comment.parent_id {
            replies.entry(parent_id).or_default().push(comment);
        } else {
            comments.push(comment);
        }
    }
    let mut entries = Vec::new();
    for event in thread.events {
        entries.push(TimelineEntry::Event(event));
    }
    for comment in comments {
        let thread_replies = replies.remove(&comment.id).unwrap_or_default();
        entries.push(TimelineEntry::Comment {
            comment,
            replies: thread_replies,
        });
    }
    entries.sort_by_key(|entry| match entry {
        TimelineEntry::Comment { comment, .. } => comment.created_at,
        TimelineEntry::Event(event) => event.created_at,
    });
    let entries = StoredValue::new(entries);
    let entry_view = move |entry| match entry {
        TimelineEntry::Event(event) => view! { <EventRow event/> }.into_any(),
        TimelineEntry::Comment { comment, replies } => view! {
            <CommentThread
                comment
                replies
                member=member.get_value()
                item_id
                medley_id
                reload
                expanded_threads
                collapsed_threads
                status
                in_program
                plan_only
                on_status
            />
        }
        .into_any(),
    };

    view! {
        <div class="discussion-timeline">
            {move || {
                let expanded = expanded_gaps.get();
                timeline_pieces(&entries.get_value())
                    .into_iter()
                    .map(|piece| match piece {
                        TimelinePiece::Entry(entry) => entry_view(entry),
                        TimelinePiece::Gap { key, entries } => {
                            let count = entries.len();
                            if expanded.contains(&key) {
                                view! {
                                    <div class="discussion-expanded-gap">
                                        <DiscussionGapToggle key count expanded=true expanded_gaps/>
                                        {entries.into_iter().map(entry_view).collect_view()}
                                        <DiscussionGapToggle key count expanded=true expanded_gaps/>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <DiscussionGapToggle key count expanded=false expanded_gaps/>
                                }.into_any()
                            }
                        }
                    })
                    .collect_view()
            }}
        </div>
    }
}

const KEEP_START_ENTRIES: usize = 2;
const KEEP_RECENT_ENTRIES: usize = 5;

enum TimelinePiece {
    Entry(TimelineEntry),
    Gap {
        key: uuid::Uuid,
        entries: Vec<TimelineEntry>,
    },
}

#[component]
fn DiscussionGapToggle(
    key: uuid::Uuid,
    count: usize,
    expanded: bool,
    expanded_gaps: RwSignal<HashSet<uuid::Uuid>>,
) -> impl IntoView {
    view! {
        <div class="detail-timeline-row discussion-hidden-row">
            <span class="discussion-hidden-mark" aria-hidden="true"></span>
            <button
                class="discussion-hidden-toggle"
                type="button"
                data-testid="wishlist-discussion-earlier"
                aria-expanded=expanded.to_string()
                on:click=move |_| {
                    expanded_gaps.update(|gaps| {
                        if gaps.contains(&key) {
                            gaps.remove(&key);
                        } else {
                            gaps.insert(key);
                        }
                    });
                }
            >
                <span class="discussion-hidden-tear" aria-hidden="true"></span>
                {move || if expanded {
                    tr!("wishlist-discussion-hidden-hide").to_string()
                } else {
                    tr!("wishlist-discussion-hidden", {"count" => count.to_string()}).to_string()
                }}
                <span class="discussion-hidden-tear" aria-hidden="true"></span>
            </button>
        </div>
    }
}

fn timeline_pieces(entries: &[TimelineEntry]) -> Vec<TimelinePiece> {
    if entries.len() <= KEEP_START_ENTRIES + KEEP_RECENT_ENTRIES {
        return entries.iter().cloned().map(TimelinePiece::Entry).collect();
    }
    let mut visible = vec![false; entries.len()];
    visible[..KEEP_START_ENTRIES].fill(true);
    visible[entries.len() - KEEP_RECENT_ENTRIES..].fill(true);
    for (index, entry) in entries.iter().enumerate() {
        if matches!(
            entry,
            TimelineEntry::Comment { comment, .. } if comment.thread && !comment.resolved
        ) {
            visible[index] = true;
        }
    }

    let mut pieces = Vec::new();
    let mut index = 0;
    while index < entries.len() {
        if visible[index] {
            pieces.push(TimelinePiece::Entry(entries[index].clone()));
            index += 1;
            continue;
        }
        let start = index;
        while index < entries.len() && !visible[index] {
            index += 1;
        }
        if index - start == 1 {
            pieces.push(TimelinePiece::Entry(entries[start].clone()));
            continue;
        }
        pieces.push(TimelinePiece::Gap {
            key: entries[start].id(),
            entries: entries[start..index].to_vec(),
        });
    }
    pieces
}

#[derive(Clone)]
enum TimelineEntry {
    Comment {
        comment: DiscussionComment,
        replies: Vec<DiscussionComment>,
    },
    Event(DiscussionEvent),
}

impl TimelineEntry {
    fn id(&self) -> uuid::Uuid {
        match self {
            Self::Comment { comment, .. } => comment.id,
            Self::Event(event) => event.id,
        }
    }
}

fn open_thread_count(thread: &DiscussionThread) -> usize {
    thread
        .comments
        .iter()
        .filter(|comment| comment.parent_id.is_none() && comment.thread && !comment.resolved)
        .count()
}

#[component]
pub(super) fn CommentForm(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    parent_id: Option<uuid::Uuid>,
    author_name: String,
    reload: RwSignal<u32>,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    #[prop(optional)] can_change: Option<Signal<bool>>,
    on_status: Callback<WishlistStatus>,
    #[prop(optional)] on_success: Option<Callback<()>>,
    #[prop(optional)] show_resolve: bool,
    #[prop(optional)] resolved: bool,
    #[prop(optional)] on_cancel: Option<Callback<()>>,
) -> impl IntoView {
    let body = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let nested = parent_id.is_some();
    let rejected = move || status.get() == WishlistStatus::Rejected;
    let clear_form = move || {
        body.set(String::new());
        if let Some(on_success) = on_success {
            on_success.run(());
        }
        reload.update(|value| *value += 1);
    };
    let post = move |thread: bool| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match post_comment(item_id, medley_id, parent_id, thread, &body.get()).await {
                Ok(()) => {
                    mark_open_started(status, in_program, plan_only, on_status);
                    clear_form();
                }
                Err(message) => error.set(Some(message)),
            }
            pending.set(false);
        });
    };
    let set_issue_status = move |next: WishlistStatus| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            if let Err(message) = post_draft_and_mark(
                item_id,
                medley_id,
                parent_id,
                body,
                status,
                !in_program && !plan_only,
                on_status,
            )
            .await
            {
                error.set(Some(message));
                pending.set(false);
                return;
            }
            match wishlist_set_status(item_id, medley_id, next).await {
                Ok(saved) => {
                    on_status.run(saved);
                    clear_form();
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };
    let set_thread_status = move |_| {
        let Some(comment_id) = parent_id else {
            return;
        };
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            if !resolved
                && let Err(message) = post_draft_and_mark(
                    item_id,
                    medley_id,
                    parent_id,
                    body,
                    status,
                    !in_program && !plan_only,
                    on_status,
                )
                .await
            {
                error.set(Some(message));
                pending.set(false);
                return;
            }
            match wishlist_set_thread_resolved(comment_id, !resolved).await {
                Ok(()) => {
                    body.set(String::new());
                    reload.update(|value| *value += 1);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };
    view! {
        <div class=if nested { "discussion-reply-form" } else { "detail-timeline-row discussion-composer" }>
            {member_avatar(author_name.clone())}
            <form
                class=if nested {
                    "discussion-form"
                } else {
                    "discussion-form detail-comment discussion-composer-card"
                }
                on:submit=move |event| {
                    event.prevent_default();
                    post(false);
                }
            >
                <textarea
                    class="input"
                    rows=if nested { 1 } else { 2 }
                    placeholder=move || if nested {
                        tr!("wishlist-comment-reply-placeholder")
                    } else {
                        tr!("wishlist-discussion-placeholder")
                    }
                    prop:value=move || body.get()
                    on:input=move |event| body.set(event_target_value(&event))
                    data-testid="wishlist-discussion-input"
                />
                <div class="discussion-actions">
                    <Show when=move || {
                        can_change.is_some_and(|allowed| allowed.get())
                            && !in_program
                            && !plan_only
                    }>
                        <button
                            class="btn btn-ghost btn-sm"
                            class:btn-danger=move || !rejected()
                            type="button"
                            data-testid=move || {
                                if rejected() {
                                    "wishlist-issue-reopen"
                                } else {
                                    "wishlist-issue-close"
                                }
                            }
                            disabled=move || pending.get()
                            on:click=move |_| {
                                set_issue_status(if rejected() {
                                    WishlistStatus::Open
                                } else {
                                    WishlistStatus::Rejected
                                });
                            }
                        >
                            {move || {
                                let has_draft = !body.get().trim().is_empty();
                                if rejected() {
                                    if has_draft {
                                        tr!("wishlist-issue-comment-reopen")
                                    } else {
                                        tr!("wishlist-issue-reopen")
                                    }
                                } else if has_draft {
                                    tr!("wishlist-issue-comment-close")
                                } else {
                                    tr!("wishlist-issue-close")
                                }
                            }}
                        </button>
                    </Show>
                    <Show when=move || show_resolve>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            data-testid=if resolved {
                                "wishlist-thread-reopen"
                            } else {
                                "wishlist-thread-resolve"
                            }
                            disabled=move || pending.get()
                            on:click=set_thread_status
                        >
                            {move || {
                                if resolved {
                                    tr!("wishlist-thread-reopen")
                                } else {
                                    tr!("wishlist-thread-resolve")
                                }
                            }}
                        </button>
                    </Show>
                    <Show when=move || on_cancel.is_some()>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            data-testid="wishlist-comment-reply-close"
                            disabled=move || pending.get()
                            on:click=move |_| {
                                if let Some(on_cancel) = on_cancel {
                                    on_cancel.run(());
                                }
                            }
                        >
                            {move || tr!("admin-cancel")}
                        </button>
                    </Show>
                    <Show
                        when=move || parent_id.is_none()
                        fallback=move || view! {
                            <button class="btn btn-primary btn-sm" type="submit" data-testid="wishlist-discussion-submit"
                                disabled=move || pending.get()>
                                {move || tr!("wishlist-comment-reply")}
                            </button>
                        }
                    >
                        <SplitButton
                            label=Signal::derive(move || tr!("wishlist-discussion-submit").to_string())
                            disabled=Signal::derive(move || pending.get())
                            submit=true
                            actions=Signal::derive(move || {
                                vec![
                                    SplitAction {
                                        id: "comment".to_string(),
                                        label: tr!("wishlist-discussion-submit").to_string(),
                                        description: Some(
                                            tr!("wishlist-discussion-submit-help").to_string(),
                                        ),
                                        test_id: "wishlist-discussion-comment-action".to_string(),
                                    },
                                    SplitAction {
                                        id: "thread".to_string(),
                                        label: tr!("wishlist-discussion-start-thread").to_string(),
                                        description: Some(
                                            tr!("wishlist-discussion-start-thread-help")
                                                .to_string(),
                                        ),
                                        test_id: "wishlist-discussion-start-thread".to_string(),
                                    },
                                ]
                            })
                            on_action=Callback::new(move |id| post(id == "thread"))
                            primary_test_id="wishlist-discussion-submit"
                            menu_test_id="wishlist-discussion-more"
                            menu_label=Signal::derive(move || tr!("split-button-more").to_string())
                        />
                    </Show>
                </div>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </div>
    }
}

pub(super) fn mark_open_started(
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
) {
    if !in_program && !plan_only && status.get_untracked() == WishlistStatus::Open {
        on_status.run(WishlistStatus::InProgress);
    }
}

async fn post_draft_and_mark(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    parent_id: Option<uuid::Uuid>,
    body: RwSignal<String>,
    status: Signal<WishlistStatus>,
    can_start: bool,
    on_status: Callback<WishlistStatus>,
) -> Result<(), String> {
    let text = body.get();
    if text.trim().is_empty() {
        return Ok(());
    }
    post_comment(item_id, medley_id, parent_id, false, &text).await?;
    if can_start && status.get_untracked() == WishlistStatus::Open {
        on_status.run(WishlistStatus::InProgress);
    }
    Ok(())
}

async fn post_comment(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    parent_id: Option<uuid::Uuid>,
    thread: bool,
    body: &str,
) -> Result<(), String> {
    #[cfg(feature = "hydrate")]
    {
        if parent_id.is_none() && item_id.is_none() && medley_id.is_none() {
            return Err("Request failed".into());
        }
        let form = web_sys::FormData::new().map_err(|_| "Request failed".to_string())?;
        crate::pages::form_post::append_target(&form, item_id, medley_id)?;
        if let Some(parent_id) = parent_id {
            form.append_with_str("parent_id", &parent_id.to_string())
                .map_err(|_| "Request failed".to_string())?;
        }
        form.append_with_str("body", body)
            .map_err(|_| "Request failed".to_string())?;
        if thread {
            form.append_with_str("thread", "true")
                .map_err(|_| "Request failed".to_string())?;
        }
        crate::pages::form_post::send_form_request("POST", "/api/discussion/comments", Some(form))
            .await
            .map(|_| ())
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (item_id, medley_id, parent_id, thread, body);
        Ok(())
    }
}

#[cfg(feature = "hydrate")]
fn page_is_near_bottom() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Some(root) = window
        .document()
        .and_then(|document| document.document_element())
    else {
        return false;
    };
    let scroll_y = window.scroll_y().unwrap_or(0.0);
    let viewport = window
        .inner_height()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);
    scroll_y + viewport >= f64::from(root.scroll_height()) - 8.0
}

#[cfg(feature = "hydrate")]
fn scroll_page_to_bottom() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(root) = window
        .document()
        .and_then(|document| document.document_element())
    else {
        return;
    };
    window.scroll_to_with_x_and_y(0.0, f64::from(root.scroll_height()));
}

#[component]
fn CommentThread(
    comment: DiscussionComment,
    replies: Vec<DiscussionComment>,
    member: Member,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    reload: RwSignal<u32>,
    expanded_threads: RwSignal<HashSet<uuid::Uuid>>,
    collapsed_threads: RwSignal<HashSet<uuid::Uuid>>,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
) -> impl IntoView {
    let comment_id = comment.id;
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
    let can_reply = move || !deleted && (!is_thread || replies_open() || !has_replies);
    let show_reply_form = move || can_reply() && reply_open.get();
    let resolve_pending = RwSignal::new(false);
    let resolve_error = RwSignal::new(Option::<String>::None);
    let set_resolved = move |_| {
        if resolve_pending.get() {
            return;
        }
        resolve_pending.set(true);
        resolve_error.set(None);
        let next_resolved = !resolved;
        leptos::task::spawn_local(async move {
            match wishlist_set_thread_resolved(comment_id, next_resolved).await {
                Ok(()) => {
                    if next_resolved {
                        expanded_threads.update(|ids| {
                            ids.remove(&comment_id);
                        });
                    } else {
                        expanded_threads.update(|ids| {
                            ids.insert(comment_id);
                        });
                        collapsed_threads.update(|ids| {
                            ids.remove(&comment_id);
                        });
                    }
                    reload.update(|value| *value += 1);
                }
                Err(message) => resolve_error.set(Some(message.to_string())),
            }
            resolve_pending.set(false);
        });
    };

    view! {
        <div
            class="detail-timeline-row"
            data-testid=if is_thread { "wishlist-discussion-thread" } else { "wishlist-discussion-comment" }
            data-open-thread=if is_thread && !resolved { "true" } else { "false" }
        >
            {member_avatar(comment.author_name.clone())}
            <article
                class="detail-comment"
                class:discussion-thread=is_thread
                class:is-resolved=resolved
            >
                <CommentBody
                    comment
                    member=member.clone()
                    reload
                    resolved=is_thread && resolved
                    open=is_thread && !resolved
                    can_resolve=is_thread && !deleted
                    resolve_pending
                    on_resolve=Callback::new(set_resolved)
                    show_reply=Signal::derive(move || !is_thread && can_reply() && !reply_open.get())
                    on_reply=Callback::new(move |_| reply_open.set(true))
                />
                <Show when=move || has_replies>
                    <button
                        class="discussion-replies-toggle"
                        class:is-open=move || replies_open()
                        type="button"
                        aria-expanded=move || replies_open().to_string()
                        data-testid="wishlist-discussion-replies-toggle"
                        on:click=move |_| {
                            let threads = if resolved {
                                expanded_threads
                            } else {
                                collapsed_threads
                            };
                            threads.update(|ids| {
                                if !ids.remove(&comment_id) {
                                    ids.insert(comment_id);
                                }
                            });
                        }
                    >
                        <ChevronDownIcon/>
                        <Show
                            when=move || replies_open()
                            fallback=move || view! {
                                <span class="discussion-replies-toggle-avatars" aria-hidden="true">
                                    {reply_avatars.get_value().into_iter().map(member_avatar).collect_view()}
                                </span>
                                <span class="discussion-replies-count">{replies_label(reply_count)}</span>
                                <span>{tr!("wishlist-thread-last-reply", {"name" => last_reply_name.get_value()})}</span>
                            }
                        >
                            {move || tr!("wishlist-thread-collapse-replies")}
                        </Show>
                    </button>
                </Show>
                <Show when=move || has_replies && replies_open()>
                    <div class="discussion-replies">
                        {replies.clone().into_iter().map(|reply| {
                            view! {
                                <div class="discussion-reply" data-testid="wishlist-discussion-comment">
                                    <CommentBody comment=reply member=member.clone() reload nested=true/>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </Show>
                <Show when=move || is_thread && can_reply() && !reply_open.get()>
                    <button
                        class="discussion-thread-reply"
                        type="button"
                        data-testid="wishlist-comment-reply-open"
                        on:click=move |_| reply_open.set(true)
                    >
                        {move || tr!("wishlist-comment-reply-placeholder")}
                    </button>
                </Show>
                <Show when=show_reply_form>
                    <CommentForm
                        item_id
                        medley_id
                        parent_id=Some(comment_id)
                        author_name=member_name.clone()
                        reload
                        status
                        in_program
                        plan_only
                        on_status
                        show_resolve=is_thread
                        resolved
                        on_cancel=Callback::new(move |_| reply_open.set(false))
                        on_success=Callback::new(move |_| {
                            reply_open.set(false);
                            expanded_threads.update(|ids| {
                                ids.insert(comment_id);
                            });
                            collapsed_threads.update(|ids| {
                                ids.remove(&comment_id);
                            });
                        })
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

fn reply_avatars(replies: &[DiscussionComment]) -> Vec<String> {
    let mut seen = HashSet::new();
    replies
        .iter()
        .filter(|&reply| seen.insert(reply.author_name.clone()))
        .map(|reply| reply.author_name.clone())
        .take(3)
        .collect()
}

#[component]
fn CommentBody(
    comment: DiscussionComment,
    member: Member,
    reload: RwSignal<u32>,
    #[prop(optional)] resolved: bool,
    #[prop(optional)] open: bool,
    #[prop(optional)] nested: bool,
    #[prop(optional)] can_resolve: bool,
    #[prop(optional)] resolve_pending: Option<RwSignal<bool>>,
    #[prop(optional)] on_resolve: Option<Callback<()>>,
    #[prop(optional)] show_reply: Option<Signal<bool>>,
    #[prop(optional)] on_reply: Option<Callback<()>>,
) -> impl IntoView {
    let comment_id = comment.id;
    let author = comment.author_name.clone();
    let avatar_name = author.clone();
    let header_avatar_name = avatar_name.clone();
    let created_at = comment.created_at;
    let edited = comment.edited_at.is_some();
    let revisions = StoredValue::new(comment.revisions.clone());
    let history_open = RwSignal::new(false);
    let html = comment.html.clone();
    let deleted = comment.deleted;
    let can_edit = comment.author_id == Some(member.id) && !deleted;
    let can_delete = can_edit;
    let editing = RwSignal::new(false);
    let original_body = StoredValue::new(comment.body.clone());
    let draft = RwSignal::new(comment.body.clone());
    let pending = RwSignal::new(false);
    let confirming_delete = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let attachments = comment.attachments.clone();
    let delete_comment = move |_| {
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_delete_comment(comment_id).await {
                Ok(()) => {
                    confirming_delete.set(false);
                    reload.update(|value| *value += 1);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <div class="discussion-comment-body" class:is-nested=nested>
            <Show when=move || nested>
                {member_avatar(avatar_name.clone())}
            </Show>
            <div>
                <header class="detail-comment-header">
                    <Show when=move || !nested>
                        <span class="discussion-comment-avatar">
                            {member_avatar(header_avatar_name.clone())}
                        </span>
                    </Show>
                    <strong>{author.clone()}</strong>
                    <TimelineTime created_at/>
                    <Show when=move || edited && !deleted>
                        {if revisions.get_value().is_empty() {
                            view! {
                                <span
                                    class="discussion-comment-edited"
                                    data-testid="wishlist-comment-edited"
                                >
                                    {move || tr!("wishlist-comment-edited")}
                                </span>
                            }
                            .into_any()
                        } else {
                            view! {
                                <button
                                    class="discussion-comment-edited"
                                    type="button"
                                    data-testid="wishlist-comment-edited"
                                    aria-expanded=move || history_open.get().to_string()
                                    on:click=move |_| history_open.update(|open| *open = !*open)
                                >
                                    {move || tr!("wishlist-comment-edited")}
                                </button>
                            }
                            .into_any()
                        }}
                    </Show>
                    <Show when=move || open>
                        <span
                            class="discussion-thread-status is-open"
                            data-testid="wishlist-thread-open"
                        >
                            {move || tr!("wishlist-thread-open")}
                        </span>
                    </Show>
                    <Show when=move || resolved>
                        <span
                            class="discussion-thread-status is-resolved"
                            data-testid="wishlist-thread-resolved"
                        >
                            {move || tr!("wishlist-thread-resolved")}
                        </span>
                    </Show>
                    <div class="discussion-comment-actions">
                        <Show when=move || show_reply.is_some_and(|show| show.get())>
                            <button
                                class="icon-button"
                                type="button"
                                aria-label=move || tr!("wishlist-comment-reply")
                                title=move || tr!("wishlist-comment-reply")
                                data-testid="wishlist-comment-reply-open"
                                on:click=move |_| {
                                    if let Some(on_reply) = on_reply {
                                        on_reply.run(());
                                    }
                                }
                            >
                                <CommentsIcon/>
                            </button>
                        </Show>
                        <Show when=move || can_resolve>
                            <button
                                class="icon-button"
                                type="button"
                                aria-label=move || {
                                    if resolved {
                                        tr!("wishlist-thread-reopen")
                                    } else {
                                        tr!("wishlist-thread-resolve")
                                    }
                                }
                                title=move || {
                                    if resolved {
                                        tr!("wishlist-thread-reopen")
                                    } else {
                                        tr!("wishlist-thread-resolve")
                                    }
                                }
                                data-testid=if resolved {
                                    "wishlist-thread-reopen"
                                } else {
                                    "wishlist-thread-resolve"
                                }
                                disabled=move || resolve_pending.is_some_and(|pending| pending.get())
                                on:click=move |_| {
                                    if let Some(on_resolve) = on_resolve {
                                        on_resolve.run(());
                                    }
                                }
                            >
                                {if resolved {
                                    view! { <ReopenIcon/> }.into_any()
                                } else {
                                    view! { <CheckIcon/> }.into_any()
                                }}
                            </button>
                        </Show>
                        <Show when=move || can_edit>
                            <EditIconButton
                                label=Signal::derive(move || tr!("wishlist-edit"))
                                test_id="wishlist-comment-edit"
                                on_click=Callback::new(move |_| editing.set(true))
                            />
                        </Show>
                        <Show when=move || can_delete>
                            <DeleteIconButton
                                label=Signal::derive(move || tr!("wishlist-delete"))
                                test_id="wishlist-comment-delete"
                                disabled=pending.into()
                                on_click=Callback::new(move |_| confirming_delete.set(true))
                            />
                        </Show>
                    </div>
                </header>
                <Show when=move || history_open.get() && !revisions.get_value().is_empty()>
                    <div data-testid="wishlist-comment-history">
                        <RevisionHistory revisions=revisions.get_value() plain=false/>
                    </div>
                </Show>
                <Show
                    when=move || deleted
                    fallback=move || view! {
                        <Show
                            when=move || editing.get()
                            fallback={
                                let html = html.clone();
                                move || view! { <div class="comment-body" inner_html=html.clone()></div> }
                            }
                        >
                            <textarea
                                class="input"
                                prop:value=move || draft.get()
                                on:input=move |event| draft.set(event_target_value(&event))
                                data-testid="wishlist-comment-edit-body"
                            />
                            <div class="discussion-actions">
                                <button
                                    class="btn btn-ghost btn-sm"
                                    type="button"
                                    data-testid="wishlist-comment-edit-cancel"
                                    disabled=move || pending.get()
                                    on:click=move |_| {
                                        draft.set(original_body.get_value());
                                        editing.set(false);
                                    }
                                >
                                    {move || tr!("admin-cancel")}
                                </button>
                                <button
                                    class="btn btn-primary btn-sm"
                                    type="button"
                                    data-testid="wishlist-comment-save"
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
                                    }
                                >
                                    {move || tr!("wishlist-comment-save")}
                                </button>
                            </div>
                        </Show>
                    }
                >
                    <p class="muted">{move || tr!("wishlist-comment-deleted")}</p>
                </Show>
                <ul class="comment-attachments">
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
                <ConfirmDeleteDialog
                    open=confirming_delete
                    pending
                    title=Signal::derive(move || tr!("wishlist-comment-delete-title").to_string())
                    message=Signal::derive(move || tr!("wishlist-comment-delete-confirm").to_string())
                    on_confirm=Callback::new(delete_comment)
                    dialog_test_id="wishlist-comment-delete-dialog"
                    confirm_test_id="wishlist-comment-confirm-delete"
                    cancel_test_id="wishlist-comment-cancel-delete"
                />
            </div>
        </div>
    }
}

#[component]
fn EventRow(event: DiscussionEvent) -> impl IntoView {
    let name = event.actor_name.clone();
    let created_at = event.created_at;
    let event = StoredValue::new(event);
    view! {
        <div class="detail-timeline-row discussion-event" data-testid="wishlist-discussion-event">
            {member_avatar(name.clone())}
            <p>
                <strong>{name}</strong>
                {move || {
                    let event = event.get_value();
                    match event.kind.as_str() {
                        "status" => status_event_view(&event.detail),
                        "song_info" => song_info_event_view(&event.detail),
                        "category" => category_event_view(&event.detail),
                        "labels" => label_event_view(&event.detail),
                        "title" => title_event_view(&event.detail),
                        _ => event_copy(
                            event_text(&event).into_any(),
                            event_short_text(&event).into_any(),
                        ),
                    }
                }}
                <TimelineTime created_at/>
            </p>
        </div>
    }
}

#[component]
pub(super) fn TimelineTime(
    created_at: DateTime<Utc>,
    #[prop(optional)] plain: bool,
) -> impl IntoView {
    let full = created_at.format("%d.%m.%Y, %H:%M").to_string();
    view! {
        <time
            class="discussion-time discussion-time-full"
            datetime=created_at.to_rfc3339()
            title=full.clone()
        >
            {move || timeline_time_text(created_at, plain, false)}
        </time>
        <time
            class="discussion-time discussion-time-short"
            datetime=created_at.to_rfc3339()
            title=full
        >
            {move || timeline_time_text(created_at, plain, true)}
        </time>
    }
}

#[derive(Debug, PartialEq, Eq)]
enum RelativeTime {
    JustNow,
    Minutes(i64),
    Hours(i64),
    Days(i64),
    Date,
}

fn relative_time(created_at: DateTime<Utc>, now: DateTime<Utc>) -> RelativeTime {
    let seconds = (now - created_at).num_seconds().max(0);
    if seconds < 60 {
        return RelativeTime::JustNow;
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return RelativeTime::Minutes(minutes);
    }
    let hours = minutes / 60;
    if hours < 24 {
        return RelativeTime::Hours(hours);
    }
    let days = hours / 24;
    if days < 30 {
        return RelativeTime::Days(days);
    }
    RelativeTime::Date
}

fn timeline_time_text(created_at: DateTime<Utc>, plain: bool, short: bool) -> String {
    let label = timeline_time_label(created_at, short);
    if plain { label } else { format!("· {label}") }
}

fn timeline_time_label(created_at: DateTime<Utc>, short: bool) -> String {
    match relative_time(created_at, Utc::now()) {
        RelativeTime::JustNow => tr!(if short {
            "wishlist-time-just-now-short"
        } else {
            "wishlist-time-just-now"
        })
        .to_string(),
        RelativeTime::Minutes(1) => tr!(if short {
            "wishlist-time-minute-short"
        } else {
            "wishlist-time-minute"
        })
        .to_string(),
        RelativeTime::Minutes(count) => tr!(
            if short {
                "wishlist-time-minutes-short"
            } else {
                "wishlist-time-minutes"
            },
            {"count" => count.to_string()}
        )
        .to_string(),
        RelativeTime::Hours(1) => tr!(if short {
            "wishlist-time-hour-short"
        } else {
            "wishlist-time-hour"
        })
        .to_string(),
        RelativeTime::Hours(count) => tr!(
            if short {
                "wishlist-time-hours-short"
            } else {
                "wishlist-time-hours"
            },
            {"count" => count.to_string()}
        )
        .to_string(),
        RelativeTime::Days(1) => tr!(if short {
            "wishlist-time-day-short"
        } else {
            "wishlist-time-day"
        })
        .to_string(),
        RelativeTime::Days(count) => tr!(
            if short {
                "wishlist-time-days-short"
            } else {
                "wishlist-time-days"
            },
            {"count" => count.to_string()}
        )
        .to_string(),
        RelativeTime::Date => {
            let date = short_date(created_at, Utc::now());
            if short {
                date
            } else {
                tr!("wishlist-time-on", {"date" => date}).to_string()
            }
        }
    }
}

fn short_date(created_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let german = use_context::<I18n>()
        .map(|i18n| i18n.language.get().id == "de")
        .unwrap_or(true);
    let months = if german {
        [
            "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sep.", "Okt.", "Nov.",
            "Dez.",
        ]
    } else {
        [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
    };
    let month = months[created_at.month0() as usize];
    if created_at.year() == now.year() {
        if german {
            format!("{}. {month}", created_at.day())
        } else {
            format!("{} {month}", created_at.day())
        }
    } else if german {
        format!("{}. {month} {}", created_at.day(), created_at.year())
    } else {
        format!("{} {month} {}", created_at.day(), created_at.year())
    }
}

fn status_event_view(detail: &str) -> AnyView {
    let (from, to) = match detail.split_once('\n') {
        Some((from, to)) => (
            Some(
                from.parse::<WishlistStatus>()
                    .unwrap_or(WishlistStatus::Open),
            ),
            to.lines()
                .last()
                .unwrap_or(to)
                .parse::<WishlistStatus>()
                .unwrap_or(WishlistStatus::Open),
        ),
        None => (
            None,
            detail
                .parse::<WishlistStatus>()
                .unwrap_or(WishlistStatus::Open),
        ),
    };
    event_copy(
        view! {
            {if from.is_some() {
                tr!("wishlist-event-status-from")
            } else {
                tr!("wishlist-event-status")
            }}
            {from.map(|status| view! { <StatusBadge status/> })}
            {from.is_some().then(|| tr!("wishlist-event-status-to"))}
            <StatusBadge status=to/>
            {label_event_end(
                tr!("wishlist-event-status-changed").to_string(),
                from.is_some(),
            )}
        }
        .into_any(),
        view! {
            {from.map(|status| view! { <StatusBadge status/> })}
            {from.is_some().then_some("→")}
            <StatusBadge status=to/>
        }
        .into_any(),
    )
}

fn title_event_view(detail: &str) -> AnyView {
    match detail.split_once('\n') {
        Some((from, to)) => event_copy(
            view! {
                {tr!("wishlist-event-title-from", {"title" => from.to_string()})}
                {tr!("wishlist-event-title-to", {"title" => to.to_string()})}
                {label_event_end(tr!("wishlist-event-title-changed").to_string(), true)}
            }
            .into_any(),
            view! {
                {format!("„{from}“ → „{to}“")}
            }
            .into_any(),
        ),
        None => event_copy(
            tr!("wishlist-event-title", {"detail" => detail.to_string()}).into_any(),
            format!("„{detail}“").into_any(),
        ),
    }
}

fn label_event_view(detail: &str) -> AnyView {
    let changes = parse_label_changes(detail);
    if changes.is_empty() {
        return tr!("wishlist-event-labels").into_any();
    }
    let added = changes
        .iter()
        .filter(|change| change.added)
        .cloned()
        .collect::<Vec<_>>();
    let removed = changes
        .iter()
        .filter(|change| !change.added)
        .cloned()
        .collect::<Vec<_>>();
    let has_added = !added.is_empty();
    let has_removed = !removed.is_empty();
    let mixed = has_added && has_removed;
    let added_badges = added.iter().cloned().map(label_badge).collect_view();
    let removed_badges = removed.iter().cloned().map(label_badge).collect_view();
    event_copy(
        view! {
            {has_added.then(|| tr!("wishlist-event-label-added"))}
            {added.into_iter().map(label_badge).collect_view()}
            {label_event_end(tr!("wishlist-event-label-added-end").to_string(), has_added)}
            {mixed.then(|| format!(" {} ", tr!("wishlist-event-labels-and")))}
            {has_removed.then(|| {
                if mixed {
                    tr!("wishlist-event-label-removed-mixed")
                } else {
                    tr!("wishlist-event-label-removed")
                }
            })}
            {removed.into_iter().map(label_badge).collect_view()}
            {label_event_end(tr!("wishlist-event-label-removed-end").to_string(), has_removed)}
        }
        .into_any(),
        view! {
            {has_added.then_some("+")}
            {added_badges}
            {has_removed.then_some("−")}
            {removed_badges}
        }
        .into_any(),
    )
}

fn label_event_end(text: String, show: bool) -> Option<String> {
    (show && !text.is_empty()).then_some(text)
}

fn label_badge(change: LabelChange) -> impl IntoView {
    view! {
        <span class="badge label-badge" style=format!("--label-color: {}", change.color)>
            {change.name}
        </span>
    }
}

fn event_text(event: &DiscussionEvent) -> String {
    match event.kind.as_str() {
        "medley_songs" => tr!("wishlist-event-medley-songs").to_string(),
        "program" => tr!("wishlist-event-program").to_string(),
        _ => event.detail.clone(),
    }
}

fn event_short_text(event: &DiscussionEvent) -> String {
    match event.kind.as_str() {
        "medley_songs" => tr!("wishlist-event-medley-songs-short").to_string(),
        "program" => tr!("wishlist-event-program-short").to_string(),
        _ => event.detail.clone(),
    }
}

fn event_copy(full: AnyView, short: AnyView) -> AnyView {
    view! {
        <span class="discussion-event-full">{full}</span>
        <span class="discussion-event-short">{short}</span>
    }
    .into_any()
}

fn category_event_view(detail: &str) -> AnyView {
    let Some((from, to)) = parse_category_change(detail) else {
        return tr!("wishlist-event-category").into_any();
    };
    let from = from.map(|name| category_label(&name));
    let to = category_label(&to);
    let changed_from = from.is_some();
    let short_from = from.clone();
    let short_to = to.clone();
    event_copy(
        view! {
            {if changed_from {
                tr!("wishlist-event-category-from")
            } else {
                tr!("wishlist-event-category-set")
            }}
            {from.map(|from| view! { <span class="category-badge">{from}</span> })}
            {changed_from.then(|| tr!("wishlist-event-category-to"))}
            <span class="category-badge">{to}</span>
            {label_event_end(
                if changed_from {
                    tr!("wishlist-event-category-changed")
                } else {
                    tr!("wishlist-event-category-set-end")
                }
                .to_string(),
                true,
            )}
        }
        .into_any(),
        view! {
            {short_from.map(|from| view! { <span class="category-badge">{from}</span> })}
            {changed_from.then_some("→")}
            <span class="category-badge">{short_to}</span>
        }
        .into_any(),
    )
}

fn parse_category_change(detail: &str) -> Option<(Option<String>, String)> {
    let body = detail.strip_suffix('\n')?;
    match body.split_once('\n') {
        Some((from, to)) => Some((Some(from.to_string()), to.to_string())),
        None => Some((None, body.to_string())),
    }
}

fn category_label(name: &str) -> String {
    if name.is_empty() {
        tr!("wishlist-uncategorized").to_string()
    } else {
        name.to_string()
    }
}

fn song_info_event_view(detail: &str) -> AnyView {
    let (field, from, to) = parse_song_info_change(detail);
    let field = field.to_string();
    let from = from.map(str::to_string);
    let to = to.to_string();
    let short_name = song_info_short_name(&field);
    match (field.as_str(), from.as_deref(), to.is_empty()) {
        ("link" | "tempo" | "key", Some(from), false) if !from.is_empty() => event_copy(
            view! {
                {song_info_text(&field, "from")}
                {song_info_badge(&field, from.to_string())}
                {song_info_text(&field, "to")}
                {song_info_badge(&field, to.clone())}
                {label_event_end(song_info_text(&field, "changed"), true)}
            }
            .into_any(),
            view! {
                {short_name}
                {song_info_badge(&field, from.to_string())}
                "→"
                {song_info_badge(&field, to)}
            }
            .into_any(),
        ),
        ("link" | "tempo" | "key", Some(_), false) => event_copy(
            view! {
                {song_info_text(&field, "set")}
                {song_info_badge(&field, to.clone())}
                {label_event_end(song_info_text(&field, "set-end"), true)}
            }
            .into_any(),
            view! {
                {short_name}
                {song_info_badge(&field, to)}
            }
            .into_any(),
        ),
        ("link" | "tempo" | "key", None, false) => event_copy(
            view! {
                {song_info_text(&field, "legacy")}
                {song_info_badge(&field, to.clone())}
            }
            .into_any(),
            view! {
                {short_name}
                {song_info_badge(&field, to)}
            }
            .into_any(),
        ),
        ("link" | "tempo" | "key", Some(from), true) if !from.is_empty() => event_copy(
            view! {
                {song_info_text(&field, "cleared-from")}
                {song_info_badge(&field, from.to_string())}
                {label_event_end(song_info_text(&field, "cleared-end"), true)}
            }
            .into_any(),
            view! {
                {short_name}
                {song_info_badge(&field, from.to_string())}
                {tr!("wishlist-event-removed-short")}
            }
            .into_any(),
        ),
        ("link", _, true) => event_copy(
            tr!("wishlist-event-song-info-link-cleared").into_any(),
            tr!("wishlist-event-link-short").into_any(),
        ),
        ("tempo", _, true) => event_copy(
            tr!("wishlist-event-song-info-tempo-cleared").into_any(),
            tr!("wishlist-event-tempo-short").into_any(),
        ),
        ("key", _, true) => event_copy(
            tr!("wishlist-event-song-info-key-cleared").into_any(),
            tr!("wishlist-event-key-short").into_any(),
        ),
        _ => tr!("wishlist-event-song-info").into_any(),
    }
}

fn song_info_short_name(field: &str) -> String {
    match field {
        "link" => tr!("wishlist-event-link-short").to_string(),
        "tempo" => tr!("wishlist-event-tempo-short").to_string(),
        _ => tr!("wishlist-event-key-short").to_string(),
    }
}

fn parse_song_info_change(detail: &str) -> (&str, Option<&str>, &str) {
    let mut lines = detail.splitn(3, '\n');
    let field = lines.next().unwrap_or(detail);
    let first = lines.next().unwrap_or("");
    match lines.next() {
        Some(to) => (field, Some(first), to),
        None => (field, None, first),
    }
}

fn song_info_badge(field: &str, value: String) -> AnyView {
    match field {
        "link" => view! {
            <a
                class="badge music-detail song-link"
                href=value
                target="_blank"
                rel="noopener noreferrer"
            >
                <LinkIcon />
                {tr!("wishlist-open-link")}
            </a>
        }
        .into_any(),
        "tempo" => view! {
            <span class="badge music-detail">
                {tr!("wishlist-tempo-badge", {"tempo" => value})}
            </span>
        }
        .into_any(),
        _ => view! { <span class="badge music-detail">{value}</span> }.into_any(),
    }
}

fn song_info_text(field: &str, kind: &str) -> String {
    match (field, kind) {
        ("link", "from") => tr!("wishlist-event-song-info-link-from").to_string(),
        ("link", "to") => tr!("wishlist-event-song-info-link-to").to_string(),
        ("link", "changed") => tr!("wishlist-event-song-info-link-changed").to_string(),
        ("link", "set") => tr!("wishlist-event-song-info-link-set").to_string(),
        ("link", "set-end") => tr!("wishlist-event-song-info-link-set-end").to_string(),
        ("link", "legacy") => tr!("wishlist-event-song-info-link").to_string(),
        ("link", "cleared-from") => tr!("wishlist-event-song-info-link-cleared-from").to_string(),
        ("link", _) => tr!("wishlist-event-song-info-link-cleared-end").to_string(),
        ("tempo", "from") => tr!("wishlist-event-song-info-tempo-from").to_string(),
        ("tempo", "to") => tr!("wishlist-event-song-info-tempo-to").to_string(),
        ("tempo", "changed") => tr!("wishlist-event-song-info-tempo-changed").to_string(),
        ("tempo", "set") => tr!("wishlist-event-song-info-tempo-set").to_string(),
        ("tempo", "set-end") => tr!("wishlist-event-song-info-tempo-set-end").to_string(),
        ("tempo", "legacy") => tr!("wishlist-event-song-info-tempo").to_string(),
        ("tempo", "cleared-from") => tr!("wishlist-event-song-info-tempo-cleared-from").to_string(),
        ("tempo", _) => tr!("wishlist-event-song-info-tempo-cleared-end").to_string(),
        (_, "from") => tr!("wishlist-event-song-info-key-from").to_string(),
        (_, "to") => tr!("wishlist-event-song-info-key-to").to_string(),
        (_, "changed") => tr!("wishlist-event-song-info-key-changed").to_string(),
        (_, "set") => tr!("wishlist-event-song-info-key-set").to_string(),
        (_, "set-end") => tr!("wishlist-event-song-info-key-set-end").to_string(),
        (_, "legacy") => tr!("wishlist-event-song-info-key").to_string(),
        (_, "cleared-from") => tr!("wishlist-event-song-info-key-cleared-from").to_string(),
        _ => tr!("wishlist-event-song-info-key-cleared-end").to_string(),
    }
}

#[cfg(feature = "ssr")]
fn server_error(error: impl ToString) -> ServerFnError {
    ServerFnError::new(error.to_string())
}

#[server(WishlistDiscussion, "/api")]
pub(crate) async fn wishlist_discussion(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
) -> Result<DiscussionThread, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let target = crate::models::discussion::target_from_ids(item_id, medley_id)
        .map_err(|_| ServerFnError::new("Choose a song or a medley"))?;
    let mut thread = crate::models::discussion::load_thread(&pool, target)
        .await
        .map_err(server_error)?;
    for comment in &mut thread.comments {
        if !comment.deleted {
            comment.html = render_comment(&comment.body, &thread.mention_names);
        }
    }
    Ok(thread)
}

#[server(WishlistEditComment, "/api")]
pub(crate) async fn wishlist_edit_comment(
    comment_id: uuid::Uuid,
    body: String,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::discussion::edit_comment(&pool, comment_id, member.id, &body)
        .await
        .map_err(server_error)
}

#[server(WishlistDeleteComment, "/api")]
pub(crate) async fn wishlist_delete_comment(comment_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::discussion::delete_comment(&pool, comment_id, member.id)
        .await
        .map_err(server_error)
}

#[server(WishlistSetThreadResolved, "/api")]
pub(crate) async fn wishlist_set_thread_resolved(
    comment_id: uuid::Uuid,
    resolved: bool,
) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    crate::models::discussion::set_thread_resolved(&pool, comment_id, resolved)
        .await
        .map_err(server_error)
}

#[server(WishlistPageFiles, "/api")]
pub(crate) async fn wishlist_page_files(
    #[server(default)] item_id: Option<uuid::Uuid>,
    #[server(default)] medley_id: Option<uuid::Uuid>,
) -> Result<Vec<crate::models::PageFile>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_member().await?;
    let target = crate::models::discussion::target_from_ids(item_id, medley_id)
        .map_err(|_| ServerFnError::new("Choose a song or a medley"))?;
    crate::models::page_files::list_files(&pool, target)
        .await
        .map_err(server_error)
}

#[server(WishlistDeletePageFile, "/api")]
pub(crate) async fn wishlist_delete_page_file(file_id: uuid::Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = crate::auth::session::require_member().await?;
    crate::models::page_files::delete_file(
        &pool,
        file_id,
        member.id,
        member.role == crate::models::MemberRole::Admin,
    )
    .await
    .map_err(server_error)
}

/// Renders comment Markdown and highlights @mentions of active members.
pub(super) fn render_comment(markdown: &str, mention_names: &[String]) -> String {
    let parser = Parser::new_ext(markdown, Options::empty()).map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        other => other,
    });
    let events = highlight_mentions(parser, mention_names);
    let mut rendered = String::new();
    html::push_html(&mut rendered, events.into_iter());
    ammonia::Builder::default()
        .add_tag_attributes("span", ["class"])
        .rm_tags(["img"])
        .clean(&rendered)
        .to_string()
}

fn highlight_mentions<'a>(
    parser: impl Iterator<Item = Event<'a>>,
    mention_names: &[String],
) -> Vec<Event<'a>> {
    let mut events = Vec::new();
    let mut skip_mentions = 0usize;
    for event in parser {
        match event {
            Event::Start(Tag::Link { .. } | Tag::CodeBlock(_)) => {
                skip_mentions += 1;
                events.push(event);
            }
            Event::End(TagEnd::Link | TagEnd::CodeBlock) => {
                skip_mentions = skip_mentions.saturating_sub(1);
                events.push(event);
            }
            Event::Code(_) => events.push(event),
            Event::Text(text) if skip_mentions == 0 => {
                events.extend(mention_events(&text, mention_names));
            }
            other => events.push(other),
        }
    }
    events
}

fn mention_events<'a>(text: &str, mention_names: &[String]) -> Vec<Event<'a>> {
    let mut events = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        if at > 0 {
            events.push(Event::Text(CowStr::from(rest[..at].to_string())));
        }
        let after = &rest[at + 1..];
        if let Some(name) = matching_name(after, mention_names) {
            events.push(Event::Html(CowStr::from(format!(
                "<span class=\"mention\">@{}</span>",
                html_escape(name)
            ))));
            rest = &after[name.len()..];
        } else {
            events.push(Event::Text(CowStr::from("@".to_string())));
            rest = after;
        }
    }
    if !rest.is_empty() {
        events.push(Event::Text(CowStr::from(rest.to_string())));
    }
    events
}

fn matching_name<'a>(after: &'a str, mention_names: &'a [String]) -> Option<&'a str> {
    mention_names.iter().find_map(|name| {
        after
            .starts_with(name)
            .then_some(name.as_str())
            .filter(|_| {
                after[name.len()..]
                    .chars()
                    .next()
                    .is_none_or(|next| !next.is_alphanumeric())
            })
    })
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{
        RelativeTime, TimelineEntry, TimelinePiece, parse_category_change, parse_song_info_change,
        relative_time, render_comment, timeline_pieces,
    };
    use crate::models::{DiscussionComment, DiscussionEvent};
    use chrono::{TimeZone, Utc};

    #[test]
    fn formats_recent_times_relatively_and_old_times_as_dates() {
        let now = Utc.with_ymd_and_hms(2026, 12, 31, 15, 0, 0).unwrap();
        assert_eq!(
            relative_time(now - chrono::Duration::seconds(20), now),
            RelativeTime::JustNow
        );
        assert_eq!(
            relative_time(now - chrono::Duration::minutes(5), now),
            RelativeTime::Minutes(5)
        );
        assert_eq!(
            relative_time(now - chrono::Duration::hours(3), now),
            RelativeTime::Hours(3)
        );
        assert_eq!(
            relative_time(now - chrono::Duration::days(2), now),
            RelativeTime::Days(2)
        );
        assert_eq!(
            relative_time(now - chrono::Duration::days(30), now),
            RelativeTime::Date
        );
    }

    #[test]
    fn reads_old_and_new_category_events() {
        assert_eq!(
            parse_category_change("Party\n"),
            Some((None, "Party".to_string()))
        );
        assert_eq!(
            parse_category_change("\nParty\n"),
            Some((Some(String::new()), "Party".to_string()))
        );
    }

    fn timeline_event(id: u128) -> TimelineEntry {
        TimelineEntry::Event(DiscussionEvent {
            id: uuid::Uuid::from_u128(id),
            actor_name: "Admin".into(),
            kind: "status".into(),
            detail: "open".into(),
            created_at: Utc::now(),
        })
    }

    fn timeline_comment(id: u128, thread: bool, resolved: bool) -> TimelineEntry {
        TimelineEntry::Comment {
            comment: DiscussionComment {
                id: uuid::Uuid::from_u128(id),
                parent_id: None,
                thread,
                resolved,
                author_id: None,
                author_name: "Admin".into(),
                body: "Text".into(),
                html: "Text".into(),
                created_at: Utc::now(),
                edited_at: None,
                deleted: false,
                attachments: Vec::new(),
                revisions: Vec::new(),
            },
            replies: Vec::new(),
        }
    }

    #[test]
    fn keeps_start_end_and_open_threads_in_order() {
        let entries = vec![
            timeline_event(1),
            timeline_event(2),
            timeline_event(3),
            timeline_event(4),
            timeline_comment(5, true, false),
            timeline_event(6),
            timeline_event(7),
            timeline_comment(8, false, false),
            timeline_event(9),
            timeline_event(10),
            timeline_event(11),
            timeline_event(12),
        ];
        let pieces = timeline_pieces(&entries);
        let mut hidden = Vec::new();
        let mut visible_ids = Vec::new();
        let mut total = 0;
        for piece in &pieces {
            match piece {
                TimelinePiece::Gap { entries, .. } => {
                    hidden.push(entries.len());
                    total += entries.len();
                }
                TimelinePiece::Entry(entry) => {
                    visible_ids.push(entry.id());
                    total += 1;
                }
            }
        }
        assert_eq!(hidden, vec![2, 2]);
        assert_eq!(
            visible_ids,
            [1, 2, 5, 8, 9, 10, 11, 12].map(uuid::Uuid::from_u128)
        );
        assert_eq!(total, 12);
    }

    #[test]
    fn reads_old_and_new_song_info_events() {
        assert_eq!(parse_song_info_change("key\nG"), ("key", None, "G"));
        assert_eq!(parse_song_info_change("key\n\nG"), ("key", Some(""), "G"));
        assert_eq!(
            parse_song_info_change("tempo\n120\n128"),
            ("tempo", Some("120"), "128")
        );
        assert_eq!(
            parse_song_info_change("link\nhttps://old\n"),
            ("link", Some("https://old"), "")
        );
    }

    #[test]
    fn strips_script_and_javascript_links() {
        let html = render_comment("<script>alert(1)</script>\n\n[x](javascript:alert(1))", &[]);
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn highlights_longest_mention_with_spaces() {
        let html = render_comment(
            "Hi @Anna Maria and @Anna",
            &["Anna Maria".into(), "Anna".into()],
        );
        assert!(html.contains("<span class=\"mention\">@Anna Maria</span>"));
        assert!(html.contains("<span class=\"mention\">@Anna</span>"));
    }

    #[test]
    fn leaves_mentions_inside_code_alone() {
        let html = render_comment("`@Anna` and @Anna", &["Anna".into()]);
        assert!(html.contains("<code>@Anna</code>"));
        assert!(html.contains("<span class=\"mention\">@Anna</span>"));
    }
}
