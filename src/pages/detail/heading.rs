use crate::components::{dismissible::DismissibleLayer, icons::ChevronDownIcon};
use crate::models::WishlistStatus;
use crate::pages::wishlist::api::wishlist_set_status;
#[cfg(feature = "hydrate")]
use leptos::ev;
use leptos::prelude::*;
use leptos_fluent::tr;

#[derive(Clone, Copy)]
pub(super) struct OpenThreadCount(pub RwSignal<usize>);

#[derive(Clone, Copy)]
struct HeadingPin {
    expanded_height: RwSignal<f64>,
    left: RwSignal<f64>,
    width: RwSignal<f64>,
}

#[component]
pub(super) fn IssueHeading(
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_plan: Signal<bool>,
    #[prop(optional)] in_medley: bool,
    can_change: bool,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    on_status: Option<Callback<WishlistStatus>>,
    byline: Signal<Option<String>>,
    medley_href: Option<String>,
    medley_name: Option<String>,
    editing: RwSignal<bool>,
    children: Children,
) -> impl IntoView {
    let medley_href = StoredValue::new(medley_href);
    let medley_name = StoredValue::new(medley_name);
    let slot = NodeRef::<leptos::html::Div>::new();
    let heading = NodeRef::<leptos::html::Header>::new();
    let stuck = RwSignal::new(false);
    let pin = HeadingPin {
        expanded_height: RwSignal::new(0.0),
        left: RwSignal::new(0.0),
        width: RwSignal::new(0.0),
    };
    watch_heading_stuck(slot, heading, stuck, pin);
    let compact = Signal::derive(move || stuck.get() && !editing.get());

    view! {
        <div class="detail-heading-block">
            <div
                class="detail-heading-slot"
                node_ref=slot
                aria-hidden="true"
                style:height=move || {
                    compact.get().then(|| format!("{}px", pin.expanded_height.get()))
                }
            ></div>
            <header
                class="detail-heading"
                class:is-stuck=move || compact.get()
                data-testid="wishlist-issue-heading"
                node_ref=heading
                style:left=move || compact.get().then(|| format!("{}px", pin.left.get()))
                style:width=move || compact.get().then(|| format!("{}px", pin.width.get()))
            >
                <div class="detail-state-line">
                    <StatusControl
                        status
                        in_program
                        plan_only
                        on_plan
                        in_medley
                        can_change
                        item_id
                        medley_id
                        on_status
                        compact
                    />
                    <Show when=move || byline.get().is_some()>
                        <span class="detail-byline">{move || byline.get().unwrap_or_default()}</span>
                    </Show>
                    <Show when=move || {
                        medley_href.get_value().is_some() && medley_name.get_value().is_some()
                    }>
                        <a
                            class="detail-byline detail-medley-link"
                            href=medley_href.get_value().unwrap_or_default()
                            data-testid="wishlist-issue-medley"
                        >
                            {medley_name.get_value().unwrap_or_default()}
                        </a>
                    </Show>
                </div>
                {children()}
                <OpenThreadsJump/>
            </header>
        </div>
    }
}

#[component]
fn OpenThreadsJump() -> impl IntoView {
    let open_threads = expect_context::<OpenThreadCount>().0;
    view! {
        <Show when=move || open_threads.get() != 0>
            <button
                class="discussion-open-threads-jump"
                type="button"
                data-testid="wishlist-issue-open-threads"
                aria-label=move || open_threads_label(open_threads.get())
                title=move || open_threads_label(open_threads.get())
                on:click=move |_| jump_to_open_thread()
            >
                <span class="discussion-open-threads-count">{move || open_threads.get().to_string()}</span>
                <span class="discussion-open-threads-label">{move || open_threads_label(open_threads.get())}</span>
            </button>
        </Show>
    }
}

fn open_threads_label(count: usize) -> String {
    if count == 1 {
        tr!("wishlist-open-thread-one").to_string()
    } else {
        tr!("wishlist-open-threads", {"count" => count.to_string()}).to_string()
    }
}

fn watch_heading_stuck(
    slot: NodeRef<leptos::html::Div>,
    heading: NodeRef<leptos::html::Header>,
    stuck: RwSignal<bool>,
    pin: HeadingPin,
) {
    #[cfg(feature = "hydrate")]
    {
        let update = move || {
            let Some(slot) = slot.get_untracked() else {
                return;
            };
            let Some(heading) = heading.get_untracked() else {
                return;
            };
            let Some(topbar) = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.query_selector("body > header").ok().flatten())
            else {
                return;
            };
            let topbar_bottom = topbar.get_bounding_client_rect().bottom();
            let next = if stuck.get_untracked() {
                slot.get_bounding_client_rect().top() <= topbar_bottom + 0.5
            } else {
                heading.get_bounding_client_rect().top() <= topbar_bottom + 0.5
            };
            if next {
                let rect = slot.get_bounding_client_rect();
                pin.left.set(rect.left());
                pin.width.set(rect.width());
                if !stuck.get_untracked() {
                    pin.expanded_height
                        .set(heading.get_bounding_client_rect().height());
                }
            }
            if stuck.get_untracked() != next {
                fade_heading_switch(&heading);
                stuck.set(next);
            }
        };
        Effect::new(move |_| {
            slot.get();
            heading.get();
            update();
        });
        let scroll = window_event_listener(ev::scroll, move |_| update());
        let resize = window_event_listener(ev::resize, move |_| update());
        on_cleanup(move || {
            scroll.remove();
            resize.remove();
        });
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (slot, heading, stuck, pin);
    }
}

fn jump_to_open_thread() {
    #[cfg(feature = "hydrate")]
    if let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| {
            document
                .query_selector("[data-open-thread='true']")
                .ok()
                .flatten()
        })
    {
        element.scroll_into_view();
    }
}

fn status_label(
    status: WishlistStatus,
    in_program: bool,
    on_plan: bool,
    in_medley: bool,
) -> String {
    if in_program {
        tr!("wishlist-issue-in-program").to_string()
    } else if on_plan {
        tr!("wishlist-issue-on-plan").to_string()
    } else if in_medley {
        tr!("wishlist-issue-in-medley").to_string()
    } else {
        match status {
            WishlistStatus::Open => tr!("wishlist-issue-open").to_string(),
            WishlistStatus::InProgress => tr!("wishlist-issue-in-progress").to_string(),
            WishlistStatus::Ready => tr!("wishlist-issue-ready").to_string(),
            WishlistStatus::Rejected => tr!("wishlist-issue-rejected").to_string(),
        }
    }
}

#[component]
pub(crate) fn StatusBadge(
    #[prop(into)] status: Signal<WishlistStatus>,
    #[prop(optional)] in_program: bool,
    #[prop(optional, into)] on_plan: Signal<bool>,
    #[prop(optional)] in_medley: bool,
    #[prop(optional)] test_id: Option<&'static str>,
    #[prop(optional, into)] compact: Signal<bool>,
) -> impl IntoView {
    let stored = move || !in_program && !on_plan.get() && !in_medley;
    let label = move || status_label(status.get(), in_program, on_plan.get(), in_medley);
    view! {
        <span
            class="detail-state"
            class:is-compact=move || compact.get()
            class:is-in-progress=move || stored() && status.get() == WishlistStatus::InProgress
            class:is-ready=move || stored() && status.get() == WishlistStatus::Ready
            class:is-rejected=move || stored() && status.get() == WishlistStatus::Rejected
            class:is-in-program=in_program
            class:is-on-plan=move || !in_program && on_plan.get()
            class:is-in-medley=move || !in_program && !on_plan.get() && in_medley
            title=move || compact.get().then(label)
            data-testid=test_id.unwrap_or("")
        >
            <span aria-hidden="true"></span>
            {move || {
                if compact.get() {
                    view! { <span class="sr-only">{label}</span> }.into_any()
                } else {
                    view! { <span class="detail-state-label">{label}</span> }.into_any()
                }
            }}
        </span>
    }
}

/// Status badge. Creators and admins can change the review status on the wishlist.
#[component]
pub(super) fn StatusControl(
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_plan: Signal<bool>,
    #[prop(optional)] in_medley: bool,
    can_change: bool,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    on_status: Option<Callback<WishlistStatus>>,
    #[prop(optional, into)] compact: Signal<bool>,
) -> impl IntoView {
    let on_plan_now = move || plan_only || on_plan.get();
    let editable = can_change && !in_program && !plan_only && !in_medley;
    let open = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let panel_ref = NodeRef::<leptos::html::Section>::new();
    let close = Callback::new(move |_| open.set(false));
    let choose_status = move |next: WishlistStatus| {
        if pending.get_untracked() || status.get_untracked() == next {
            open.set(false);
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_set_status(item_id, medley_id, next).await {
                Ok(saved) => {
                    if let Some(on_status) = on_status {
                        on_status.run(saved);
                    }
                    open.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <div class="detail-status-picker">
            <Show
                when=move || editable && !on_plan_now()
                fallback=move || view! {
                    <StatusBadge
                        status
                        in_program
                        on_plan=Signal::derive(on_plan_now)
                        in_medley
                        test_id="wishlist-issue-status"
                        compact
                    />
                }
            >
                <button
                    class="detail-state"
                    class:is-in-progress=move || status.get() == WishlistStatus::InProgress
                    class:is-ready=move || status.get() == WishlistStatus::Ready
                    class:is-rejected=move || status.get() == WishlistStatus::Rejected
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded=move || open.get().to_string()
                    aria-label=move || tr!("wishlist-issue-status-change")
                    title=move || compact.get().then(|| status_label(status.get(), false, false, false))
                    data-testid="wishlist-issue-status"
                    disabled=move || pending.get()
                    on:click=move |event| {
                        event.stop_propagation();
                        open.update(|is_open| *is_open = !*is_open);
                    }
                >
                    <span aria-hidden="true"></span>
                    <span class="detail-state-label">{move || status_label(status.get(), false, false, false)}</span>
                    <ChevronDownIcon/>
                </button>
                <DismissibleLayer
                    open=open.into()
                    on_close=close
                    panel_ref
                    trigger_selector=".detail-status-picker > .detail-state"
                >
                    <section
                        class="detail-status-menu"
                        role="dialog"
                        data-testid="wishlist-issue-status-menu"
                        node_ref=panel_ref
                    >
                        {[
                            (WishlistStatus::Open, "wishlist-issue-status-open"),
                            (WishlistStatus::InProgress, "wishlist-issue-status-in-progress"),
                            (WishlistStatus::Ready, "wishlist-issue-status-ready"),
                        ]
                        .into_iter()
                        .map(|(value, test_id)| {
                            view! {
                                <button
                                    type="button"
                                    data-testid=test_id
                                    aria-pressed=move || (status.get() == value).to_string()
                                    on:click=move |_| choose_status(value)
                                >
                                    {move || status_label(value, false, false, false)}
                                </button>
                            }
                        })
                        .collect_view()}
                    </section>
                </DismissibleLayer>
            </Show>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </div>
    }
}

#[cfg(feature = "hydrate")]
fn fade_heading_switch(heading: &web_sys::HtmlElement) {
    if heading_prefers_reduced_motion() {
        return;
    }
    let _ = heading.set_attribute("data-switching", "");
    let heading = heading.clone();
    set_timeout(
        move || {
            let _ = heading.remove_attribute("data-switching");
        },
        std::time::Duration::from_millis(20),
    );
}

#[cfg(feature = "hydrate")]
fn heading_prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|media| media.matches())
}
