use super::chrome::member_avatar;
use super::discussion_api::wishlist_discussion;
use super::discussion_event::EventRow;
use super::discussion_thread::CommentThread;
#[cfg(feature = "hydrate")]
use super::heading::OpenThreadCount;
use super::heading::OpenThreadsJump;
use crate::components::split_button::{SplitAction, SplitButton};
use crate::models::{DiscussionComment, DiscussionEvent, DiscussionThread, Member, WishlistStatus};
use crate::pages::wishlist::api::wishlist_set_status;
use leptos::prelude::*;
use leptos_fluent::tr;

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
) -> impl IntoView {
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
    let expanded_threads = RwSignal::new(std::collections::HashSet::<uuid::Uuid>::new());
    let collapsed_threads = RwSignal::new(std::collections::HashSet::<uuid::Uuid>::new());

    view! {
        <section class="wishlist-discussion" data-testid="wishlist-discussion-panel">
            <div class="wishlist-discussion-heading">
                <h2>{move || tr!("wishlist-discussion-title")}</h2>
                <OpenThreadsJump test_id="wishlist-discussion-open-threads"/>
            </div>
            <div class="wishlist-discussion-flow">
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
            </div>
        </section>
    }
}

#[component]
fn DiscussionTimeline(
    thread: DiscussionThread,
    member: Member,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    reload: RwSignal<u32>,
    expanded_threads: RwSignal<std::collections::HashSet<uuid::Uuid>>,
    collapsed_threads: RwSignal<std::collections::HashSet<uuid::Uuid>>,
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

    view! {
        <div class="wishlist-discussion-timeline">
            {entries.into_iter().map(|entry| match entry {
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
                }.into_any(),
            }).collect_view()}
        </div>
    }
}

#[derive(Clone)]
enum TimelineEntry {
    Comment {
        comment: DiscussionComment,
        replies: Vec<DiscussionComment>,
    },
    Event(DiscussionEvent),
}

#[cfg(feature = "hydrate")]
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
                item_id, medley_id, parent_id, body, status, in_program, plan_only, on_status,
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
    let close_thread = move |_| {
        let Some(comment_id) = parent_id else {
            return;
        };
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            if let Err(message) = post_draft_and_mark(
                item_id, medley_id, parent_id, body, status, in_program, plan_only, on_status,
            )
            .await
            {
                error.set(Some(message));
                pending.set(false);
                return;
            }
            match super::discussion_api::wishlist_set_thread_resolved(comment_id, true).await {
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
        <div class=if nested { "wishlist-discussion-reply-form" } else { "wishlist-issue-timeline-row wishlist-discussion-composer" }>
            {member_avatar(author_name.clone())}
            <form
                class=if nested {
                    "wishlist-discussion-form"
                } else {
                    "wishlist-discussion-form wishlist-issue-comment wishlist-discussion-composer-card"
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
                <div class="wishlist-discussion-actions">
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
                                if rejected() {
                                    tr!("wishlist-issue-reopen")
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
                            data-testid="wishlist-thread-resolve"
                            disabled=move || pending.get()
                            on:click=close_thread
                        >
                            {move || tr!("wishlist-thread-resolve")}
                        </button>
                    </Show>
                    <Show
                        when=move || parent_id.is_none()
                        fallback=move || view! {
                            <button class="btn btn-primary btn-sm" type="submit" data-testid="wishlist-discussion-submit"
                                disabled=move || pending.get()>
                                {move || {
                                    if resolved {
                                        tr!("wishlist-thread-reopen")
                                    } else {
                                        tr!("wishlist-comment-reply")
                                    }
                                }}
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
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
) -> Result<(), String> {
    let text = body.get();
    if text.trim().is_empty() {
        return Ok(());
    }
    post_comment(item_id, medley_id, parent_id, false, &text).await?;
    mark_open_started(status, in_program, plan_only, on_status);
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
