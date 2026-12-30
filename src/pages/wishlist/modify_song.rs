use super::song_lookup::SongFeatureLookupButton;
use crate::models::wishlist_musical_keys;
use leptos::prelude::*;
use leptos_fluent::tr;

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
    test_id_prefix: Option<&'static str>,
) -> impl IntoView {
    let field_id = |suffix: &str, default: &str| match test_id_prefix {
        Some(prefix) => format!("{prefix}-{suffix}"),
        None => default.to_string(),
    };
    let lookup_test_id = match test_id_prefix {
        Some("medley-new-song") => "medley-new-song-lookup-features",
        _ => "wishlist-lookup-features",
    };
    let key_options = wishlist_musical_keys()
        .map(|key| {
            let value = key.clone();
            view! { <option value=value>{key}</option> }
        })
        .collect_view();
    let locked = Signal::derive(move || disabled.get() || pending.get());

    view! {
        <label class="field">
            <span class="field-label">{move || tr!("wishlist-link-label")}</span>
            <input
                class="input"
                data-testid=field_id("link", "wishlist-link")
                type="url"
                maxlength="2048"
                placeholder="https://"
                prop:value=move || link.get()
                on:input=move |event| link.set(event_target_value(&event))
                disabled=move || locked.get()
            />
        </label>
        <label class="field">
            <span class="field-label">{move || tr!("wishlist-tempo-label")}</span>
            <input
                class="input"
                data-testid=field_id("tempo", "wishlist-tempo")
                type="number"
                min="20"
                max="300"
                step="1"
                placeholder="120"
                prop:value=move || tempo.get()
                on:input=move |event| tempo.set(event_target_value(&event))
                disabled=move || locked.get()
            />
        </label>
        <label class="field">
            <span class="field-label">{move || tr!("wishlist-key-label")}</span>
            <select
                class="input"
                data-testid=field_id("key", "wishlist-key")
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
