use crate::models::{SongMetadataAssignment, SongMetadataOptions};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn SongMetadataBadges(assignment: Signal<SongMetadataAssignment>) -> impl IntoView {
    view! {
        <Show when=move || !assignment.get().labels.is_empty()>
            <div class="wishlist-metadata-badges">
            <For
                each=move || assignment.get().labels
                key=|label| label.id
                children=move |label| view! {
                    <span
                        class="wishlist-badge wishlist-label-badge"
                        style=move || format!("--label-color: {}", label.color)
                    >
                        {label.name}
                    </span>
                }
            />
            </div>
        </Show>
    }
}

#[component]
pub(super) fn SongMetadataFields(
    label_ids: RwSignal<Vec<uuid::Uuid>>,
    disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <div class="wishlist-metadata-fields">
            <SongLabelPicker label_ids disabled/>
        </div>
    }
}

#[component]
pub(super) fn SongLabelPicker(
    label_ids: RwSignal<Vec<uuid::Uuid>>,
    disabled: Signal<bool>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let selected_labels = Memo::new(move |_| {
        let selected = label_ids.get();
        options
            .get()
            .labels
            .into_iter()
            .filter(|label| selected.contains(&label.id))
            .collect::<Vec<_>>()
    });
    let filtered_labels = Memo::new(move |_| {
        let query = query.get().trim().to_lowercase();
        options
            .get()
            .labels
            .into_iter()
            .filter(|label| label.name.to_lowercase().contains(&query))
            .collect::<Vec<_>>()
    });
    let escape_listener = window_event_listener(
        leptos::ev::keydown,
        move |event: leptos::ev::KeyboardEvent| {
            if event.key() == "Escape" && open.get() && !disabled.get() {
                open.set(false);
                query.set(String::new());
            }
        },
    );
    on_cleanup(move || escape_listener.remove());

    view! {
        <div class="wishlist-label-picker" data-testid="wishlist-label-picker">
            <div class="wishlist-selected-labels" aria-label=move || tr!("wishlist-labels-selected")>
                <For
                    each=move || selected_labels.get()
                    key=|label| label.id
                    children=move |label| {
                        let label_id = label.id;
                        let label_name = label.name.clone();
                        let label_color = label.color.clone();
                        view! {
                            <span
                                class="wishlist-badge wishlist-label-badge wishlist-selected-label"
                                style=format!("--label-color: {label_color}")
                            >
                                {label_name.clone()}
                                <button
                                    class="wishlist-selected-label-remove"
                                    type="button"
                                    aria-label=move || tr!("wishlist-label-remove", {"name" => label_name.clone()})
                                    on:click=move |_| label_ids.update(|ids| ids.retain(|id| *id != label_id))
                                    disabled=move || disabled.get()
                                    data-testid=format!("wishlist-label-remove-{label_id}")
                                >
                                    "×"
                                </button>
                            </span>
                        }
                    }
                />
                <Show when=move || selected_labels.get().is_empty()>
                    <span class="muted">{move || tr!("wishlist-labels-none")}</span>
                </Show>
            </div>
            <Show when=move || !options.get().labels.is_empty()>
                <button
                    class="btn btn-ghost btn-sm wishlist-label-picker-trigger"
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded=move || open.get().to_string()
                    on:click=move |_| {
                        query.set(String::new());
                        open.update(|is_open| *is_open = !*is_open);
                    }
                    disabled=move || disabled.get()
                    data-testid="wishlist-label-picker-open"
                >
                    {move || tr!("wishlist-labels-edit")}
                </button>
            </Show>
            <Show when=move || open.get()>
                <button
                    class="wishlist-label-picker-backdrop"
                    type="button"
                    aria-label=move || tr!("wishlist-label-picker-close")
                    on:click=move |_| {
                        open.set(false);
                        query.set(String::new());
                    }
                ></button>
                <section
                    class="wishlist-label-picker-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("wishlist-labels-edit")
                    data-testid="wishlist-label-picker-panel"
                >
                    <header class="wishlist-label-picker-header">
                        <h3>{move || tr!("wishlist-labels-edit")}</h3>
                        <button
                            class="btn btn-ghost btn-sm"
                            type="button"
                            aria-label=move || tr!("wishlist-label-picker-close")
                            on:click=move |_| {
                                open.set(false);
                                query.set(String::new());
                            }
                            data-testid="wishlist-label-picker-close"
                        >
                            "×"
                        </button>
                    </header>
                    <label class="field wishlist-label-search">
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
                    <div class="wishlist-label-picker-options" role="group" aria-label=move || tr!("wishlist-labels")>
                        <For
                            each=move || filtered_labels.get()
                            key=|label| label.id
                            children=move |label| {
                                let label_id = label.id;
                                let selected = Memo::new(move |_| label_ids.get().contains(&label_id));
                                view! {
                                    <label class="wishlist-label-picker-option">
                                        <input
                                            type="checkbox"
                                            data-testid=format!("wishlist-label-{label_id}")
                                            prop:checked=move || selected.get()
                                            on:change=move |_| label_ids.update(|ids| {
                                                if ids.contains(&label_id) {
                                                    ids.retain(|id| *id != label_id);
                                                } else {
                                                    ids.push(label_id);
                                                }
                                            })
                                            disabled=move || disabled.get()
                                        />
                                        <span
                                            class="wishlist-badge wishlist-label-badge"
                                            style=format!("--label-color: {}", label.color)
                                        >
                                            {label.name}
                                        </span>
                                    </label>
                                }
                            }
                        />
                        <Show when=move || filtered_labels.get().is_empty()>
                            <p class="muted" role="status">{move || tr!("wishlist-label-search-empty")}</p>
                        </Show>
                    </div>
                </section>
            </Show>
        </div>
    }
}
