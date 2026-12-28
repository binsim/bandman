use crate::components::icons::{ChevronDownIcon, ChevronUpIcon, MoveIcon};
use leptos::prelude::*;

/// Up, down and move buttons shared by the plan and program boards.
#[component]
pub fn OrderButtons(
    can_up: Signal<bool>,
    can_down: Signal<bool>,
    up_label: Signal<String>,
    down_label: Signal<String>,
    move_label: Signal<String>,
    up_test_id: &'static str,
    down_test_id: &'static str,
    move_test_id: &'static str,
    #[prop(optional)] button_class: &'static str,
    on_up: Callback<leptos::ev::MouseEvent>,
    on_down: Callback<leptos::ev::MouseEvent>,
    on_move: Callback<()>,
) -> impl IntoView {
    let class = if button_class.is_empty() {
        "btn btn-ghost btn-sm".to_string()
    } else {
        format!("btn btn-ghost btn-sm {button_class}")
    };
    view! {
        <button
            class=class.clone()
            type="button"
            aria-label=move || up_label.get()
            title=move || up_label.get()
            disabled=move || !can_up.get()
            on:click=move |event| on_up.run(event)
            data-testid=up_test_id
        >
            <ChevronUpIcon />
        </button>
        <button
            class=class.clone()
            type="button"
            aria-label=move || down_label.get()
            title=move || down_label.get()
            disabled=move || !can_down.get()
            on:click=move |event| on_down.run(event)
            data-testid=down_test_id
        >
            <ChevronDownIcon />
        </button>
        <button
            class=class
            type="button"
            aria-label=move || move_label.get()
            title=move || move_label.get()
            on:click=move |_| on_move.run(())
            data-testid=move_test_id
        >
            <MoveIcon />
        </button>
    }
}
