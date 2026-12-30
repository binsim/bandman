use super::chrome::member_initial;
use super::discussion_api::wishlist_discussion;
use super::discussion_thread::CommentThread;
use super::heading::OpenThreadsJump;
#[cfg(feature = "hydrate")]
use super::heading::OpenThreadCount;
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
                                    reload
                                    expanded_threads
                                    collapsed_threads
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
                    initial=member_initial(&member_store.get_value().name)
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
    reload: RwSignal<u32>,
    expanded_threads: RwSignal<std::collections::HashSet<uuid::Uuid>>,
    collapsed_threads: RwSignal<std::collections::HashSet<uuid::Uuid>>,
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
    entries.sort_by_key(TimelineEntry::created_at);

    view! {
        <div class="wishlist-discussion-timeline">
            {entries.into_iter().map(|entry| match entry {
                TimelineEntry::Event(event) => view! { <EventRow event/> }.into_any(),
                TimelineEntry::Comment { comment, replies } => view! {
                    <CommentThread comment replies member=member.get_value() reload expanded_threads collapsed_threads/>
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

impl TimelineEntry {
    fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        match self {
            Self::Comment { comment, .. } => comment.created_at,
            Self::Event(event) => event.created_at,
        }
    }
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
fn EventRow(event: DiscussionEvent) -> impl IntoView {
    view! {
        <div class="wishlist-issue-timeline-row wishlist-discussion-event" data-testid="wishlist-discussion-event">
            <span class="wishlist-discussion-event-badge" aria-hidden="true"></span>
            <EventBody event/>
        </div>
    }
}

#[component]
fn EventBody(event: DiscussionEvent) -> impl IntoView {
    let name = event.actor_name.clone();
    match event.kind.as_str() {
        "status" => {
            let status = event.detail.clone();
            view! {
                <p>
                    {tr!("wishlist-event-status", {"name" => name})}
                    " "
                    <span
                        class="wishlist-issue-state"
                        class:is-in-progress=status == "in_progress"
                        class:is-ready=status == "ready"
                        class:is-rejected=status == "rejected"
                    >
                        <span aria-hidden="true"></span>
                        {status_event_label(&status)}
                    </span>
                </p>
            }.into_any()
        }
        "labels" => match parse_label_change(&event.detail) {
            Some((added, label, color)) => view! {
                <p>
                    {if added {
                        tr!("wishlist-event-label-added", {"name" => name}).to_string()
                    } else {
                        tr!("wishlist-event-label-removed", {"name" => name}).to_string()
                    }}
                    " "
                    <span class="wishlist-badge wishlist-label-badge" style=format!("--label-color: {color}")>
                        {label}
                    </span>
                </p>
            }.into_any(),
            None => view! { <p>{tr!("wishlist-event-labels", {"name" => name}).to_string()}</p> }.into_any(),
        },
        _ => view! { <p>{event_text(&event)}</p> }.into_any(),
    }
}

fn parse_label_change(detail: &str) -> Option<(bool, String, String)> {
    let mut parts = detail.splitn(3, '\n');
    let change = parts.next()?;
    let name = parts.next()?.to_string();
    let color = parts.next()?.to_string();
    match change {
        "added" => Some((true, name, color)),
        "removed" => Some((false, name, color)),
        _ => None,
    }
}

fn event_text(event: &DiscussionEvent) -> String {
    let name = event.actor_name.clone();
    let detail = event.detail.clone();
    match event.kind.as_str() {
        "title" => tr!("wishlist-event-title", {"name" => name, "detail" => detail}).to_string(),
        "song_info" => tr!("wishlist-event-song-info", {"name" => name}).to_string(),
        "category" => tr!("wishlist-event-category", {"name" => name}).to_string(),
        "medley_songs" => tr!("wishlist-event-medley-songs", {"name" => name}).to_string(),
        "program" => tr!("wishlist-event-program", {"name" => name}).to_string(),
        _ => format!("{name}: {detail}"),
    }
}

fn status_event_label(detail: &str) -> String {
    match detail {
        "in_progress" => tr!("wishlist-issue-in-progress").to_string(),
        "ready" => tr!("wishlist-issue-ready").to_string(),
        "rejected" => tr!("wishlist-issue-rejected").to_string(),
        _ => tr!("wishlist-issue-open").to_string(),
    }
}

#[component]
pub(super) fn CommentForm(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    parent_id: Option<uuid::Uuid>,
    initial: String,
    reload: RwSignal<u32>,
    #[prop(optional)] status: Option<Signal<WishlistStatus>>,
    #[prop(optional)] in_program: bool,
    #[prop(optional)] plan_only: bool,
    #[prop(optional)] can_change: Option<Signal<bool>>,
    #[prop(optional)] on_status: Option<Callback<WishlistStatus>>,
    #[prop(optional)] on_success: Option<Callback<()>>,
    #[prop(optional)] show_resolve: bool,
    #[prop(optional)] resolved: bool,
) -> impl IntoView {
    let body = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let show_issue_actions = parent_id.is_none() && status.is_some() && can_change.is_some();
    let clear_form = move || {
        body.set(String::new());
        if let Some(on_success) = on_success {
            on_success.run(());
        }
        reload.update(|value| *value += 1);
    };
    let submit = move |_| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match post_comment(item_id, medley_id, parent_id, false, &body.get()).await {
                Ok(()) => clear_form(),
                Err(message) => error.set(Some(message)),
            }
            pending.set(false);
        });
    };
    let set_issue_status = move |next: WishlistStatus, with_comment: bool| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            if with_comment
                && !body.get().trim().is_empty()
                && let Err(message) =
                    post_comment(item_id, medley_id, parent_id, false, &body.get()).await
            {
                error.set(Some(message));
                pending.set(false);
                return;
            }
            match wishlist_set_status(item_id, medley_id, next).await {
                Ok(saved) => {
                    if let Some(on_status) = on_status {
                        on_status.run(saved);
                    }
                    clear_form();
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };
    let start_thread = move |_| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match post_comment(item_id, medley_id, parent_id, true, &body.get()).await {
                Ok(()) => clear_form(),
                Err(message) => error.set(Some(message)),
            }
            pending.set(false);
        });
    };

    let nested = parent_id.is_some();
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
            if !body.get().trim().is_empty()
                && let Err(message) =
                    post_comment(item_id, medley_id, parent_id, false, &body.get()).await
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
        <div class=if nested { "wishlist-discussion-reply-form" } else { "wishlist-issue-timeline-row wishlist-discussion-note-row wishlist-discussion-composer" }>
            <div class=if nested { "wishlist-discussion-form-fields" } else { "wishlist-issue-comment wishlist-discussion-composer-card" }>
            <span class="wishlist-issue-avatar" aria-hidden="true">{initial.clone()}</span>
            <form
                class="wishlist-discussion-form"
                on:submit=move |event| {
                    event.prevent_default();
                    submit(());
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
                    <div class="wishlist-discussion-actions-end">
                        <Show when=move || {
                            show_issue_actions
                                && can_change.is_some_and(|allowed| allowed.get())
                                && !in_program
                                && !plan_only
                        }>
                            <Show when=move || status.is_some_and(|value| value.get() != WishlistStatus::Rejected)>
                                <button
                                    class="btn btn-ghost btn-danger btn-sm"
                                    type="button"
                                    data-testid="wishlist-issue-close"
                                    disabled=move || pending.get()
                                    on:click=move |_| set_issue_status(WishlistStatus::Rejected, true)
                                >
                                    {move || tr!("wishlist-issue-close")}
                                </button>
                            </Show>
                            <Show when=move || status.is_some_and(|value| value.get() == WishlistStatus::Rejected)>
                                <button
                                    class="btn btn-ghost btn-sm"
                                    type="button"
                                    data-testid="wishlist-issue-reopen"
                                    disabled=move || pending.get()
                                    on:click=move |_| set_issue_status(WishlistStatus::Open, true)
                                >
                                    {move || tr!("wishlist-issue-reopen")}
                                </button>
                            </Show>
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
                                on_action=Callback::new(move |id| {
                                    if id == "thread" {
                                        start_thread(());
                                    } else {
                                        submit(());
                                    }
                                })
                                primary_test_id="wishlist-discussion-submit"
                                menu_test_id="wishlist-discussion-more"
                                menu_label=Signal::derive(move || tr!("split-button-more").to_string())
                            />
                        </Show>
                    </div>
                </div>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
            </div>
        </div>
    }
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
        let form = web_sys::FormData::new().map_err(|_| "Request failed".to_string())?;
        if let Some(item_id) = item_id {
            form.append_with_str("item_id", &item_id.to_string())
                .map_err(|_| "Request failed".to_string())?;
        }
        if let Some(medley_id) = medley_id {
            form.append_with_str("medley_id", &medley_id.to_string())
                .map_err(|_| "Request failed".to_string())?;
        }
        if let Some(parent_id) = parent_id {
            form.append_with_str("parent_id", &parent_id.to_string())
                .map_err(|_| "Request failed".to_string())?;
        } else if item_id.is_none() && medley_id.is_none() {
            return Err("Request failed".into());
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
    let Some(root) = window.document().and_then(|document| document.document_element()) else {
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
    let Some(root) = window.document().and_then(|document| document.document_element()) else {
        return;
    };
    window.scroll_to_with_x_and_y(0.0, f64::from(root.scroll_height()));
}

