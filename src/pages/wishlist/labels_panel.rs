use crate::components::{
    icons::GearIcon,
    label_picker::{LabelOption, LabelPicker},
};
use crate::models::SongMetadataOptions;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn WishlistLabelsPanel(
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    pending: RwSignal<bool>,
    save_pending: RwSignal<bool>,
    save_error: RwSignal<Option<String>>,
    on_change: Callback<Vec<uuid::Uuid>>,
) -> impl IntoView {
    let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
    let open = RwSignal::new(false);
    let label_options = Signal::derive(move || {
        metadata_options
            .get()
            .labels
            .into_iter()
            .map(|label| LabelOption {
                id: label.id,
                name: label.name,
                color: label.color,
            })
            .collect::<Vec<_>>()
    });

    view! {
        <section
            class="wishlist-issue-sidebar-section wishlist-song-labels-panel"
            data-testid="wishlist-song-labels-panel"
            aria-busy=move || save_pending.get().to_string()
        >
            <header>
                <h2>{move || tr!("wishlist-labels")}</h2>
                <button
                    class="wishlist-icon-button label-picker-trigger"
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded=move || open.get().to_string()
                    aria-label=move || tr!("wishlist-labels-edit")
                    title=move || tr!("wishlist-labels-edit")
                    disabled=move || pending.get() || label_options.get().is_empty()
                    data-testid="wishlist-label-picker-open"
                    on:click=move |_| open.update(|is_open| *is_open = !*is_open)
                >
                    <GearIcon />
                </button>
            </header>
            <LabelPicker
                labels=label_options
                selected_ids
                disabled=Signal::derive(move || pending.get())
                on_change
                open
            />
            <Show when=move || save_pending.get()>
                <p class="muted">{move || tr!("wishlist-labels-saving")}</p>
            </Show>
            <Show when=move || save_error.get().is_some()>
                <p class="form-error" role="alert">{move || save_error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}
