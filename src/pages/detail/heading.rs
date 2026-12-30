use super::status::StatusControl;
use crate::components::icons::CommentsIcon;
use crate::models::WishlistStatus;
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
    can_change: bool,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    on_status: Option<Callback<WishlistStatus>>,
    byline: Signal<Option<String>>,
    editing: RwSignal<bool>,
    children: Children,
) -> impl IntoView {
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
        <div class="wishlist-issue-heading-block">
            <div
                class="wishlist-issue-heading-slot"
                node_ref=slot
                aria-hidden="true"
                style:height=move || {
                    compact.get().then(|| format!("{}px", pin.expanded_height.get()))
                }
            ></div>
            <header
                class="wishlist-issue-heading"
                class:is-stuck=move || compact.get()
                data-testid="wishlist-issue-heading"
                node_ref=heading
                style:left=move || compact.get().then(|| format!("{}px", pin.left.get()))
                style:width=move || compact.get().then(|| format!("{}px", pin.width.get()))
            >
                <div class="wishlist-issue-state-line">
                    <StatusControl
                        status
                        in_program
                        plan_only
                        on_plan
                        can_change
                        item_id
                        medley_id
                        on_status
                    />
                    <Show when=move || byline.get().is_some()>
                        <span class="wishlist-issue-byline">{move || byline.get().unwrap_or_default()}</span>
                    </Show>
                </div>
                {children()}
                <Show when=move || compact.get()>
                    <OpenThreadsJump test_id="wishlist-issue-open-threads"/>
                </Show>
            </header>
        </div>
    }
}

#[component]
pub(super) fn OpenThreadsJump(#[prop(into)] test_id: &'static str) -> impl IntoView {
    let open_threads = expect_context::<OpenThreadCount>().0;
    view! {
        <Show when=move || open_threads.get() != 0>
            <button
                class="wishlist-discussion-open-threads-jump"
                type="button"
                data-testid=test_id
                aria-label=move || open_threads_label(open_threads.get())
                title=move || open_threads_label(open_threads.get())
                on:click=move |_| jump_to_open_thread()
            >
                <CommentsIcon/>
                <span>{move || open_threads.get().to_string()}</span>
            </button>
        </Show>
    }
}

pub(super) fn open_threads_label(count: usize) -> String {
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
