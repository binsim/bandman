use crate::components::dismissible::DismissibleLayer;
use leptos::prelude::*;
use leptos_fluent::tr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelOption {
    pub id: uuid::Uuid,
    pub name: String,
    pub color: String,
}

#[component]
fn LabelPills(labels: Signal<Vec<LabelOption>>) -> impl IntoView {
    view! {
        <div class="label-pills">
            <Show
                when=move || !labels.get().is_empty()
                fallback=|| view! { <span class="muted">{move || tr!("wishlist-labels-none")}</span> }
            >
                <For
                    each=move || labels.get()
                    key=|label| label.id
                    children=move |label| {
                        view! {
                            <span
                                class="badge label-badge"
                                style=format!("--label-color: {}", label.color)
                            >
                                {label.name}
                            </span>
                        }
                    }
                />
            </Show>
        </div>
    }
}

#[component]
pub fn LabelPicker(
    labels: Signal<Vec<LabelOption>>,
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    disabled: Signal<bool>,
    on_change: Callback<Vec<uuid::Uuid>>,
    open: RwSignal<bool>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let selected_labels = Memo::new(move |_| {
        let selected = selected_ids.get();
        labels
            .get()
            .into_iter()
            .filter(|label| selected.contains(&label.id))
            .collect::<Vec<_>>()
    });
    let filtered_labels = Memo::new(move |_| {
        let query = query.get().trim().to_lowercase();
        labels
            .get()
            .into_iter()
            .filter(|label| label.name.to_lowercase().contains(&query))
            .collect::<Vec<_>>()
    });
    let panel_ref = NodeRef::<leptos::html::Section>::new();
    let close = Callback::new(move |_| {
        open.set(false);
        query.set(String::new());
    });

    view! {
        <div class="label-picker" data-testid="wishlist-label-picker">
            <Show
                when=move || selected_labels.get().is_empty()
                fallback=move || view! { <LabelPills labels=Signal::derive(move || selected_labels.get())/> }
            >
                <button
                    class="label-picker-empty muted"
                    type="button"
                    disabled=move || disabled.get()
                    data-testid="wishlist-labels-none"
                    on:click=move |_| open.set(true)
                >
                    <span class="labels-none-full">{move || tr!("wishlist-labels-none")}</span>
                    <span class="labels-none-short">{move || tr!("wishlist-labels-none-short")}</span>
                </button>
            </Show>
            <DismissibleLayer
                open=open.into()
                on_close=close
                panel_ref
                trigger_selector=".label-picker-trigger, .label-picker-empty"
            >
                <section
                    class="label-picker-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("wishlist-labels-edit")
                    data-testid="wishlist-label-picker-panel"
                    node_ref=panel_ref
                >
                    <header class="label-picker-header">
                        <h3>{move || tr!("wishlist-labels")}</h3>
                    </header>
                    <label class="field">
                        <span class="field-label">{move || tr!("wishlist-label-search")}</span>
                        <input
                            class="input"
                            type="search"
                            autocomplete="off"
                            prop:value=move || query.get()
                            on:input=move |event| query.set(event_target_value(&event))
                            disabled=move || disabled.get()
                            data-testid="wishlist-label-search"
                        />
                    </label>
                    <div class="label-picker-options" role="group" aria-label=move || tr!("wishlist-labels")>
                        <For
                            each=move || filtered_labels.get()
                            key=|label| label.id
                            children=move |label| {
                                let label_id = label.id;
                                let selected = Memo::new(move |_| selected_ids.get().contains(&label_id));
                                view! {
                                    <button
                                        class="label-picker-option"
                                        type="button"
                                        aria-pressed=move || selected.get().to_string()
                                        disabled=move || disabled.get()
                                        data-testid=format!("wishlist-label-{label_id}")
                                        on:click=move |_| {
                                            let mut ids = selected_ids.get_untracked();
                                            if ids.contains(&label_id) {
                                                ids.retain(|id| *id != label_id);
                                            } else {
                                                ids.push(label_id);
                                            }
                                            selected_ids.set(ids.clone());
                                            on_change.run(ids);
                                        }
                                    >
                                        <span class="label-picker-check" aria-hidden="true">
                                            {move || if selected.get() { "✓" } else { "" }}
                                        </span>
                                        <span
                                            class="badge label-badge"
                                            style=format!("--label-color: {}", label.color)
                                        >
                                            {label.name}
                                        </span>
                                    </button>
                                }
                            }
                        />
                        <Show when=move || filtered_labels.get().is_empty()>
                            <p class="muted" role="status">{move || tr!("wishlist-label-search-empty")}</p>
                        </Show>
                    </div>
                </section>
            </DismissibleLayer>
        </div>
    }
}
