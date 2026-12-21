use leptos::{html, prelude::*};

fn pointer_outside_panel(
    event: &leptos::ev::PointerEvent,
    panel_ref: NodeRef<html::Section>,
    trigger_selector: Option<&'static str>,
) -> bool {
    #[cfg(feature = "hydrate")]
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
            target
                .dyn_ref::<web_sys::Node>()
                .is_none_or(|node| !panel.contains(Some(node)))
        })
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (event, panel_ref, trigger_selector);
        false
    }
}

#[component]
pub fn DismissibleLayer(
    open: Signal<bool>,
    on_close: Callback<()>,
    panel_ref: NodeRef<html::Section>,
    #[prop(optional)] trigger_selector: Option<&'static str>,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);
    let escape_listener = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && open.get() {
            on_close.run(());
        }
    });
    let outside_listener = window_event_listener(leptos::ev::pointerdown, move |event| {
        if open.get() && pointer_outside_panel(&event, panel_ref, trigger_selector) {
            on_close.run(());
        }
    });
    on_cleanup(move || {
        escape_listener.remove();
        outside_listener.remove();
    });

    view! {
        <Show when=move || open.get()>
            {children.with_value(|children| children())}
        </Show>
    }
}
