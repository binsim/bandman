use leptos::prelude::*;
use leptos_fluent::tr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption {
    pub id: String,
    pub label: String,
    pub test_id: String,
}

#[component]
pub fn OptionPicker(
    options: Signal<Vec<SelectOption>>,
    selected_id: Signal<String>,
    disabled: Signal<bool>,
    on_select: Callback<String>,
    trigger_label: Signal<String>,
    #[prop(optional)] trigger_test_id: Option<&'static str>,
    #[prop(optional)] compact: bool,
    #[prop(optional)] quiet: bool,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let close = move || open.set(false);
    let escape_listener = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && open.get() && !disabled.get() {
            close();
        }
    });
    on_cleanup(move || escape_listener.remove());

    view! {
        <div
            class="option-picker"
            class:is-compact=compact
            class:is-quiet=quiet
            class:is-empty=move || selected_id.get().is_empty()
        >
            <button
                class="option-picker-trigger"
                type="button"
                aria-haspopup="dialog"
                aria-expanded=move || open.get().to_string()
                disabled=move || disabled.get()
                data-testid=trigger_test_id.unwrap_or("option-picker-open")
                on:click=move |event| {
                    event.stop_propagation();
                    open.update(|is_open| *is_open = !*is_open);
                }
            >
                {move || trigger_label.get()}
            </button>
            <Show when=move || open.get()>
                <button
                    class="option-picker-backdrop"
                    type="button"
                    aria-label=move || tr!("wishlist-close-dialog")
                    on:click=move |_| close()
                ></button>
                <section
                    class="option-picker-panel"
                    role="dialog"
                    aria-modal="true"
                    data-testid="wishlist-move-category-popup"
                >
                    <div class="option-picker-options">
                        <For
                            each=move || options.get()
                            key=|option| option.id.clone()
                            children=move |option| {
                                let option_id = option.id.clone();
                                let selected = Memo::new({
                                    let option_id = option_id.clone();
                                    move |_| selected_id.get() == option_id
                                });
                                view! {
                                    <button
                                        class="option-picker-option"
                                        type="button"
                                        aria-pressed=move || selected.get().to_string()
                                        disabled=move || disabled.get()
                                        data-testid=option.test_id.clone()
                                        on:click=move |_| {
                                            if !selected.get() {
                                                on_select.run(option_id.clone());
                                            }
                                            close();
                                        }
                                    >
                                        <span class="option-picker-check" aria-hidden="true">
                                            {move || if selected.get() { "✓" } else { "" }}
                                        </span>
                                        <span>{option.label.clone()}</span>
                                    </button>
                                }
                            }
                        />
                    </div>
                </section>
            </Show>
        </div>
    }
}
