use leptos::{html::ElementType, prelude::*};

#[cfg(feature = "hydrate")]
pub fn pointer_outside<T>(
    event: &leptos::ev::PointerEvent,
    panel_ref: NodeRef<T>,
    trigger_selector: Option<&'static str>,
) -> bool
where
    T: ElementType,
    T::Output: Clone + wasm_bindgen::JsCast,
{
    use wasm_bindgen::JsCast;

    let Some(target) = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
    else {
        return true;
    };
    if let Some(selector) = trigger_selector
        && target.closest(selector).ok().flatten().is_some()
    {
        return false;
    }
    panel_ref.get_untracked().is_none_or(|panel| {
        panel.dyn_ref::<web_sys::Node>().is_none_or(|panel_node| {
            target
                .dyn_ref::<web_sys::Node>()
                .is_none_or(|target_node| !panel_node.contains(Some(target_node)))
        })
    })
}

#[cfg(not(feature = "hydrate"))]
pub fn pointer_outside<T>(
    event: &leptos::ev::PointerEvent,
    panel_ref: NodeRef<T>,
    trigger_selector: Option<&'static str>,
) -> bool
where
    T: ElementType,
{
    let _ = (event, panel_ref, trigger_selector);
    false
}

#[cfg(feature = "hydrate")]
pub fn listen_dismiss<T>(
    open: Signal<bool>,
    panel_ref: NodeRef<T>,
    on_outside: Callback<()>,
    on_escape: Callback<()>,
    trigger_selector: Option<&'static str>,
    disabled: Signal<bool>,
) where
    T: ElementType + 'static,
    T::Output: Clone + wasm_bindgen::JsCast + 'static,
{
    let escape_listener = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && open.get() && !disabled.get() {
            on_escape.run(());
        }
    });
    let outside_listener = window_event_listener(leptos::ev::pointerdown, move |event| {
        if open.get() && !disabled.get() && pointer_outside(&event, panel_ref, trigger_selector) {
            on_outside.run(());
        }
    });
    on_cleanup(move || {
        escape_listener.remove();
        outside_listener.remove();
    });
}

#[cfg(not(feature = "hydrate"))]
pub fn listen_dismiss<T>(
    open: Signal<bool>,
    panel_ref: NodeRef<T>,
    on_outside: Callback<()>,
    on_escape: Callback<()>,
    trigger_selector: Option<&'static str>,
    disabled: Signal<bool>,
) where
    T: ElementType + 'static,
    T::Output: Clone + 'static,
{
    let _ = (
        open,
        panel_ref,
        on_outside,
        on_escape,
        trigger_selector,
        disabled,
    );
}

#[component]
pub fn DismissibleLayer(
    open: Signal<bool>,
    on_close: Callback<()>,
    panel_ref: NodeRef<leptos::html::Section>,
    #[prop(optional)] trigger_selector: Option<&'static str>,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);
    listen_dismiss(
        open,
        panel_ref,
        on_close,
        on_close,
        trigger_selector,
        Signal::derive(|| false),
    );

    view! {
        <Show when=move || open.get()>
            {children.with_value(|children| children())}
        </Show>
    }
}
