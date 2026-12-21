use leptos::prelude::*;

#[cfg(feature = "hydrate")]
pub fn pointer_outside<T>(event: &leptos::ev::PointerEvent, node_ref: NodeRef<T>) -> bool
where
    T: leptos::html::ElementType,
    T::Output: Clone + wasm_bindgen::JsCast,
{
    use wasm_bindgen::JsCast;

    let Some(container) = node_ref.get_untracked() else {
        return true;
    };
    let Some(container) = container.dyn_ref::<web_sys::Node>() else {
        return true;
    };
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
        .is_none_or(|node| !container.contains(Some(&node)))
}

#[cfg(not(feature = "hydrate"))]
pub fn pointer_outside<T>(event: &leptos::ev::PointerEvent, node_ref: NodeRef<T>) -> bool
where
    T: leptos::html::ElementType,
{
    let _ = (event, node_ref);
    false
}

pub fn focus_left_editor(event: &leptos::ev::FocusEvent) -> bool {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;

        let Some(current) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok())
        else {
            return true;
        };
        event.related_target().is_none_or(|related| {
            related
                .dyn_into::<web_sys::Node>()
                .ok()
                .is_none_or(|node| !current.contains(Some(&node)))
        })
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = event;
        false
    }
}

#[cfg(feature = "hydrate")]
pub fn focus_first_field(container: &web_sys::Element) {
    use wasm_bindgen::JsCast;

    if let Ok(Some(field)) = container.query_selector("input, select, textarea")
        && let Ok(field) = field.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = field.focus();
    }
}

#[cfg(not(feature = "hydrate"))]
pub fn focus_first_field<T>(_container: &T) {}

#[component]
pub fn EditableField(
    editing: RwSignal<bool>,
    pending: Signal<bool>,
    can_edit: Signal<bool>,
    on_save: Callback<()>,
    on_cancel: Callback<()>,
    #[prop(optional)] on_start: Option<Callback<()>>,
    view: ViewFn,
    children: ChildrenFn,
) -> impl IntoView {
    let editor_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if editing.get()
            && let Some(editor) = editor_ref.get()
        {
            focus_first_field(&editor);
        }
    });
    let escape_listener = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && editing.get() && !pending.get() {
            on_cancel.run(());
        }
    });
    let outside_listener = window_event_listener(leptos::ev::pointerdown, move |event| {
        if editing.get() && !pending.get() && pointer_outside(&event, editor_ref) {
            on_save.run(());
        }
    });
    on_cleanup(move || {
        escape_listener.remove();
        outside_listener.remove();
    });

    view! {
        <div class="editable-field">
            <Show
                when=move || editing.get()
                fallback={
                    let view = view.clone();
                    move || {
                        let view = view.clone();
                        view! {
                            <div
                                class="editable-field-view"
                                class:is-editable=move || can_edit.get()
                                on:click=move |_| {
                                    if can_edit.get() && !pending.get() {
                                        if let Some(on_start) = on_start {
                                            on_start.run(());
                                        }
                                        editing.set(true);
                                    }
                                }
                            >
                                {view.run()}
                            </div>
                        }
                    }
                }
            >
                <div
                    class="editable-field-editor"
                    node_ref=editor_ref
                    on:focusout=move |event| {
                        if !pending.get() && focus_left_editor(&event) {
                            on_save.run(());
                        }
                    }
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" && !pending.get() {
                            event.prevent_default();
                            on_cancel.run(());
                        } else if event.key() == "Enter" && !pending.get() {
                            event.prevent_default();
                            on_save.run(());
                        }
                    }
                >
                    {children()}
                </div>
            </Show>
        </div>
    }
}
