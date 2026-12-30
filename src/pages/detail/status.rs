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
                    <span
                        class="wishlist-issue-state"
                        class:is-in-progress=move || !in_program && !on_plan_now() && status.get() == WishlistStatus::InProgress
                        class:is-ready=move || !in_program && !on_plan_now() && status.get() == WishlistStatus::Ready
                        class:is-rejected=move || !in_program && !on_plan_now() && status.get() == WishlistStatus::Rejected
                        class:is-in-program=in_program
                        class:is-on-plan=move || !in_program && on_plan_now()
                        data-testid="wishlist-issue-status"
                    >
                        <span aria-hidden="true"></span>
                        {move || status_label(status.get(), in_program, on_plan_now())}
                    </span>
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
                        <button
                            type="button"
                            data-testid="wishlist-issue-status-open"
                            aria-pressed=move || (status.get() == WishlistStatus::Open).to_string()
                            on:click=move |_| choose_status(WishlistStatus::Open)
                        >
                            {move || tr!("wishlist-issue-open")}
                        </button>
                        <button
                            type="button"
                            data-testid="wishlist-issue-status-in-progress"
                            aria-pressed=move || (status.get() == WishlistStatus::InProgress).to_string()
                            on:click=move |_| choose_status(WishlistStatus::InProgress)
                        >
                            {move || tr!("wishlist-issue-in-progress")}
                        </button>
                        <button
                            type="button"
                            data-testid="wishlist-issue-status-ready"
                            aria-pressed=move || (status.get() == WishlistStatus::Ready).to_string()
                            on:click=move |_| choose_status(WishlistStatus::Ready)
                        >
                            {move || tr!("wishlist-issue-ready")}
                        </button>
                    </section>
                </DismissibleLayer>
            </Show>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </div>
    }
}
