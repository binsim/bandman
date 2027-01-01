use leptos::prelude::*;

#[component]
fn StrokeIcon(children: Children) -> impl IntoView {
    view! {
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
        >
            {children()}
        </svg>
    }
}

#[component]
pub fn EditIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M12 20h9"/>
            <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z"/>
        </StrokeIcon>
    }
}

#[component]
pub fn LinkIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M14 5h5v5"/>
            <path d="M19 5 10 14"/>
            <path d="M17 13v5a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1h5"/>
        </StrokeIcon>
    }
}

#[component]
pub fn ChevronUpIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="m6 15 6-6 6 6"/>
        </StrokeIcon>
    }
}

#[component]
pub fn ChevronDownIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="m6 9 6 6 6-6"/>
        </StrokeIcon>
    }
}

#[component]
pub fn MoveIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M8 7 4 12l4 5"/>
            <path d="m16 7 4 5-4 5"/>
            <path d="M4 12h16"/>
        </StrokeIcon>
    }
}

#[component]
pub fn CommentsIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>
        </StrokeIcon>
    }
}

#[component]
pub fn CheckIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M20 6 9 17l-5-5"/>
        </StrokeIcon>
    }
}

#[component]
pub fn ReopenIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M9 14 4 9l5-5"/>
            <path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>
        </StrokeIcon>
    }
}

#[component]
pub fn PlusIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M12 5v14"/>
            <path d="M5 12h14"/>
        </StrokeIcon>
    }
}

#[component]
pub fn TrashIcon() -> impl IntoView {
    view! {
        <StrokeIcon>
            <path d="M3 6h18"/>
            <path d="M8 6V4h8v2"/>
            <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
            <path d="M10 11v6"/>
            <path d="M14 11v6"/>
        </StrokeIcon>
    }
}

#[component]
pub fn GearIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="3"/>
            <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9c.3.6.9 1 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z"/>
        </svg>
    }
}

/// An open eye, or a struck-through eye while `off` is true.
#[component]
pub fn EyeIcon(#[prop(into)] off: Signal<bool>) -> impl IntoView {
    view! {
        <svg
            aria-hidden="true"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
        >
            <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z"/>
            <circle cx="12" cy="12" r="3"/>
            <path d="M4 4l16 16" class:eye-slash-hidden=move || !off.get()/>
        </svg>
    }
}

#[component]
pub fn EditIconButton(
    label: Signal<String>,
    test_id: &'static str,
    on_click: Callback<()>,
    #[prop(optional)] disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <button
            class="icon-button"
            type="button"
            aria-label=move || label.get()
            title=move || label.get()
            data-testid=test_id
            disabled=move || disabled.get()
            on:click=move |_| on_click.run(())
        >
            <EditIcon />
        </button>
    }
}

#[component]
pub fn DeleteIconButton(
    label: Signal<String>,
    test_id: &'static str,
    on_click: Callback<()>,
    #[prop(optional)] disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <button
            class="icon-button is-danger"
            type="button"
            aria-label=move || label.get()
            title=move || label.get()
            data-testid=test_id
            disabled=move || disabled.get()
            on:click=move |_| on_click.run(())
        >
            <TrashIcon />
        </button>
    }
}
