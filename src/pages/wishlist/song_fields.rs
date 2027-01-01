use super::song_lookup::SongFeatureLookupButton;
use crate::models::wishlist_musical_notes;
use leptos::prelude::*;
use leptos_fluent::tr;

fn split_musical_key(key: &str) -> (String, bool) {
    key.strip_suffix('m')
        .map(|note| (note.to_string(), true))
        .unwrap_or_else(|| (key.to_string(), false))
}

fn join_musical_key(note: &str, minor: bool) -> String {
    if note.is_empty() {
        String::new()
    } else if minor {
        format!("{note}m")
    } else {
        note.to_string()
    }
}

#[component]
pub(crate) fn MusicalKeyPicker(
    musical_key: RwSignal<String>,
    disabled: Signal<bool>,
) -> impl IntoView {
    let note = RwSignal::new(String::new());
    let minor = RwSignal::new(false);

    Effect::new(move |_| {
        let (next_note, next_minor) = split_musical_key(&musical_key.get());
        let empty = next_note.is_empty();
        if note.get_untracked() != next_note {
            note.set(next_note);
        }
        if empty {
            return;
        }
        if minor.get_untracked() != next_minor {
            minor.set(next_minor);
        }
    });

    let write_key = move || {
        musical_key.set(join_musical_key(
            &note.get_untracked(),
            minor.get_untracked(),
        ));
    };

    view! {
        <div class="key-picker">
            <select
                class="input"
                data-testid="wishlist-key"
                prop:value=move || note.get()
                on:change=move |event| {
                    note.set(event_target_value(&event));
                    write_key();
                }
                disabled=move || disabled.get()
            >
                <option value="">{move || tr!("wishlist-key-unknown")}</option>
                {wishlist_musical_notes()
                    .iter()
                    .map(|note| {
                        let value = (*note).to_string();
                        view! { <option value=value.clone()>{value.clone()}</option> }
                    })
                    .collect_view()}
            </select>
            <div class="key-mode" role="group">
                <button
                    type="button"
                    data-testid="wishlist-key-major"
                    class:is-active=move || !minor.get()
                    aria-pressed=move || (!minor.get()).to_string()
                    disabled=move || disabled.get()
                    on:mousedown=move |event| event.prevent_default()
                    on:click=move |_| {
                        minor.set(false);
                        write_key();
                    }
                >
                    {move || tr!("wishlist-key-major")}
                </button>
                <button
                    type="button"
                    data-testid="wishlist-key-minor"
                    class:is-active=move || minor.get()
                    aria-pressed=move || minor.get().to_string()
                    disabled=move || disabled.get()
                    on:mousedown=move |event| event.prevent_default()
                    on:click=move |_| {
                        minor.set(true);
                        write_key();
                    }
                >
                    {move || tr!("wishlist-key-minor")}
                </button>
            </div>
        </div>
    }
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
                disabled=move || disabled.get()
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
                disabled=move || disabled.get()
            />
        </label>
        <div class="field">
            <span class="field-label">{move || tr!("wishlist-key-label")}</span>
            <MusicalKeyPicker musical_key disabled/>
        </div>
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
