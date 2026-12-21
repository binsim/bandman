use super::song_save::{apply_saved_song, save_song_details};
use crate::{components::inline_edit::focus_left_editor, models::WishlistItem};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn SongTitleEditor(
    item: RwSignal<WishlistItem>,
    can_edit: bool,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let title = RwSignal::new(item.get_untracked().title.clone());
    let artist = RwSignal::new(item.get_untracked().artist.clone().unwrap_or_default());
    let error = RwSignal::new(Option::<String>::None);

    let reset = move || {
        let current = item.get_untracked();
        title.set(current.title);
        artist.set(current.artist.unwrap_or_default());
        error.set(None);
        editing.set(false);
    };
    let save = Callback::new(move |_: ()| {
        if pending.get() || !editing.get() || title.get().trim().is_empty() {
            return;
        }
        let current = item.get_untracked();
        if title.get() == current.title
            && artist.get() == current.artist.clone().unwrap_or_default()
        {
            editing.set(false);
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match save_song_details(
                &current,
                title.get(),
                artist.get(),
                current.link.clone().unwrap_or_default(),
                current
                    .tempo
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                current.musical_key.clone().unwrap_or_default(),
            )
            .await
            {
                Ok(updated) => {
                    apply_saved_song(item, updated.clone());
                    on_updated.run(updated);
                    editing.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class="wishlist-issue-title-row">
                    <div class="wishlist-issue-title">
                        <h1>{move || item.get().title}</h1>
                        <Show when=move || item.get().artist.is_some()>
                            <span data-testid="wishlist-detail-artist">{move || item.get().artist}</span>
                        </Show>
                    </div>
                    <Show when=move || can_edit>
                        <button
                            class="wishlist-icon-button"
                            type="button"
                            aria-label=move || tr!("wishlist-edit-song-details")
                            title=move || tr!("wishlist-edit-song-details")
                            data-testid="wishlist-detail-edit"
                            on:click=move |_| {
                                reset();
                                editing.set(true);
                            }
                        >
                            <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                <path d="M12 20h9"/>
                                <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z"/>
                            </svg>
                        </button>
                    </Show>
                </div>
            }
        >
            <form
                class="wishlist-title-edit"
                data-testid="wishlist-song-edit-form"
                on:submit=move |event| {
                    event.prevent_default();
                    save.run(());
                }
                on:focusout=move |event| {
                    if !pending.get() && focus_left_editor(&event) {
                        save.run(());
                    }
                }
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if event.key() == "Escape" && !pending.get() {
                        event.prevent_default();
                        reset();
                    } else if event.key() == "Enter" && !pending.get() {
                        event.prevent_default();
                        save.run(());
                    }
                }
            >
                <input
                    class="input"
                    data-testid="add-song-name"
                    maxlength="120"
                    required
                    aria-label=move || tr!("wishlist-song-label")
                    prop:value=move || title.get()
                    on:input=move |event| title.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
                <input
                    class="input"
                    data-testid="wishlist-artist"
                    maxlength="120"
                    aria-label=move || tr!("wishlist-artist-label")
                    prop:value=move || artist.get()
                    on:input=move |event| artist.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </Show>
    }
}
