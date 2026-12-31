use crate::components::{dismissible::DismissibleLayer, icons::ChevronDownIcon};
use crate::models::WishlistStatus;
use crate::pages::wishlist::api::wishlist_set_status;
use leptos::prelude::*;
use leptos_fluent::tr;

fn status_label(status: WishlistStatus, in_program: bool, on_plan: bool) -> String {
    if in_program {
        tr!("wishlist-issue-in-program").to_string()
    } else if on_plan {
        tr!("wishlist-issue-on-plan").to_string()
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
pub(super) fn StatusBadge(
    #[prop(into)] status: Signal<WishlistStatus>,
    #[prop(optional)] in_program: bool,
    #[prop(optional, into)] on_plan: Signal<bool>,
    #[prop(optional)] test_id: Option<&'static str>,
) -> impl IntoView {
    let stored = move || !in_program && !on_plan.get();
    view! {
        <span
            class="wishlist-issue-state"
            class:is-in-progress=move || stored() && status.get() == WishlistStatus::InProgress
            class:is-ready=move || stored() && status.get() == WishlistStatus::Ready
            class:is-rejected=move || stored() && status.get() == WishlistStatus::Rejected
            class:is-in-program=in_program
            class:is-on-plan=move || !in_program && on_plan.get()
            data-testid=test_id.unwrap_or("")
        >
            <span aria-hidden="true"></span>
            {move || status_label(status.get(), in_program, on_plan.get())}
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
    can_change: bool,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    on_status: Option<Callback<WishlistStatus>>,
) -> impl IntoView {
    let on_plan_now = move || plan_only || on_plan.get();
    let editable = can_change && !in_program && !plan_only;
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
        <div class="wishlist-issue-status-picker">
            <Show
                when=move || editable && !on_plan_now()
                fallback=move || view! {
                    <StatusBadge
                        status
                        in_program
                        on_plan=Signal::derive(on_plan_now)
                        test_id="wishlist-issue-status"
                    />
                }
            >
                <button
                    class="wishlist-issue-state"
                    class:is-in-progress=move || status.get() == WishlistStatus::InProgress
                    class:is-ready=move || status.get() == WishlistStatus::Ready
                    class:is-rejected=move || status.get() == WishlistStatus::Rejected
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded=move || open.get().to_string()
                    aria-label=move || tr!("wishlist-issue-status-change")
                    data-testid="wishlist-issue-status"
                    disabled=move || pending.get()
                    on:click=move |event| {
                        event.stop_propagation();
                        open.update(|is_open| *is_open = !*is_open);
                    }
                >
                    <span aria-hidden="true"></span>
                    {move || status_label(status.get(), false, false)}
                    <ChevronDownIcon/>
                </button>
                <DismissibleLayer
                    open=open.into()
                    on_close=close
                    panel_ref
                    trigger_selector=".wishlist-issue-status-picker > .wishlist-issue-state"
                >
                    <section
                        class="wishlist-issue-status-menu"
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
                                    {move || status_label(value, false, false)}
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
