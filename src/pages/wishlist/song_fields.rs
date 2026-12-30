use super::song_lookup::SongFeatureLookupButton;
use crate::models::wishlist_musical_keys;
use leptos::prelude::*;
use leptos_fluent::tr;

pub(crate) fn musical_key_options() -> impl IntoView {
    wishlist_musical_keys()
        .iter()
        .map(|key| {
            let value = key.clone();
            view! { <option value=value.clone()>{value.clone()}</option> }
        })
        .collect_view()
}

#[component]
pub(crate) fn SongDetailFields(
    #[prop(into)] title: Signal<String>,
    #[prop(into)] artist: Signal<String>,
    link: RwSignal<String>,
    tempo: RwSignal<String>,
    musical_key: RwSignal<String>,
    disabled: Signal<bool>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    #[prop(default = "wishlist-lookup-features")] lookup_test_id: &'static str,
) -> impl IntoView {
    let key_options = musical_key_options();
    let locked = Signal::derive(move || disabled.get() || pending.get());

    view! {
        <label class="field">
            <span class="field-label">{move || tr!("wishlist-link-label")}</span>
            <input
                class="input"
                data-testid="wishlist-link"
                type="url"
                maxlength="2048"
                prop:value=move || link.get()
                on:input=move |event| link.set(event_target_value(&event))
                disabled=move || locked.get()
            />
        </label>
        <label class="field">
            <span class="field-label">{move || tr!("wishlist-tempo-label")}</span>
            <input
                class="input"
                data-testid="wishlist-tempo"
                type="number"
                min="20"
                max="300"
                prop:value=move || tempo.get()
                on:input=move |event| tempo.set(event_target_value(&event))
                disabled=move || locked.get()
            />
        </label>
        <label class="field">
            <span class="field-label">{move || tr!("wishlist-key-label")}</span>
            <select
                class="input"
                data-testid="wishlist-key"
                prop:value=move || musical_key.get()
                on:change=move |event| musical_key.set(event_target_value(&event))
                disabled=move || locked.get()
            >
                <option value="">{move || tr!("wishlist-key-unknown")}</option>
                {key_options}
            </select>
        </label>
        <SongFeatureLookupButton
            title
            artist
            tempo
            musical_key
            disabled
            pending
            error
            test_id=lookup_test_id
        />
    }
}
