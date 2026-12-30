use crate::components::dismissible::DismissibleLayer;
use crate::components::icons::ChevronDownIcon;
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitAction {
    pub id: String,
    pub label: String,
    pub description: Option<String>,
    pub test_id: String,
}

/// Primary button with an arrow menu for extra actions, like GitLab's Comment button.
#[component]
pub fn SplitButton(
    label: Signal<String>,
    disabled: Signal<bool>,
    actions: Signal<Vec<SplitAction>>,
    on_action: Callback<String>,
    #[prop(optional)] on_primary: Option<Callback<()>>,
    #[prop(optional)] submit: bool,
    #[prop(optional)] primary_test_id: Option<&'static str>,
    #[prop(optional)] menu_test_id: Option<&'static str>,
    #[prop(optional)] menu_label: Option<Signal<String>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let panel_ref = NodeRef::<leptos::html::Section>::new();
    let close = Callback::new(move |_| open.set(false));
    let has_actions = Signal::derive(move || !actions.get().is_empty());

    view! {
        <div class="split-button">
            <button
                class="btn btn-primary btn-sm split-button-primary"
                class:has-menu=move || has_actions.get()
                type=if submit { "submit" } else { "button" }
                disabled=move || disabled.get()
                data-testid=primary_test_id.unwrap_or("split-button-primary")
                on:click=move |_| {
                    if !submit && let Some(on_primary) = on_primary {
                        on_primary.run(());
                    }
                }
            >
                {move || label.get()}
            </button>
            <Show when=move || has_actions.get()>
                <button
                    class="btn btn-primary btn-sm split-button-toggle"
                    type="button"
                    aria-haspopup="menu"
                    aria-expanded=move || open.get().to_string()
                    aria-label=move || {
                        menu_label
                            .map(|label| label.get())
                            .unwrap_or_else(|| "More actions".to_string())
                    }
                    disabled=move || disabled.get()
                    data-testid=menu_test_id.unwrap_or("split-button-menu")
                    on:click=move |event| {
                        event.stop_propagation();
                        open.update(|is_open| *is_open = !*is_open);
                    }
                >
                    <ChevronDownIcon/>
                </button>
                <DismissibleLayer
                    open=open.into()
                    on_close=close
                    panel_ref
                    trigger_selector=".split-button-toggle"
                >
                    <section
                        class="split-button-panel"
                        role="menu"
                        node_ref=panel_ref
                    >
                        <For
                            each=move || actions.get()
                            key=|action| action.id.clone()
                            children=move |action| {
                                let action_id = action.id.clone();
                                let description = action.description.clone();
                                view! {
                                    <button
                                        class="split-button-action"
                                        type="button"
                                        role="menuitem"
                                        disabled=move || disabled.get()
                                        data-testid=action.test_id.clone()
                                        on:click=move |_| {
                                            on_action.run(action_id.clone());
                                            close.run(());
                                        }
                                    >
                                        <span class="split-button-action-label">{action.label.clone()}</span>
                                        {description.map(|text| {
                                            view! { <span class="split-button-action-help">{text}</span> }
                                        })}
                                    </button>
                                }
                            }
                        />
                    </section>
                </DismissibleLayer>
            </Show>
        </div>
    }
}
