use super::song_save::apply_saved_song;
use crate::{
    components::{
        dismissible::listen_dismiss,
        icons::EditIconButton,
        inline_edit::{focus_first_field, focus_left_editor},
    },
    models::WishlistItem,
    pages::wishlist::modify_song::wishlist_update_song_title,
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn SongTitleEditor(
    item: RwSignal<WishlistItem>,
    can_edit: bool,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
    #[prop(optional)] compact: bool,
) -> impl IntoView {
    let title = RwSignal::new(item.get_untracked().title.clone());
    let artist = RwSignal::new(item.get_untracked().artist.clone().unwrap_or_default());
    let error = RwSignal::new(Option::<String>::None);
    let form_ref = NodeRef::<leptos::html::Form>::new();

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
            match wishlist_update_song_title(current.id, title.get(), artist.get()).await {
                Ok(updated) => {
                    apply_saved_song(item, updated);
                    on_updated.run(item.get_untracked());
                    editing.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });
    Effect::new(move |_| {
        if editing.get()
            && let Some(form) = form_ref.get()
        {
            focus_first_field(&form);
        }
    });
    listen_dismiss(
        editing.into(),
        form_ref,
        save,
        Callback::new(move |_| reset()),
        None,
        pending.into(),
    );

    let edit_test_id = if compact {
        "wishlist-medley-song-edit"
    } else {
        "wishlist-detail-edit"
    };
    let form_test_id = if compact {
        "wishlist-medley-song-edit-form"
    } else {
        "wishlist-song-edit-form"
    };
    let artist_test_id = if compact {
        "wishlist-medley-song-artist"
    } else {
        "wishlist-detail-artist"
    };

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class=if compact {
                    "wishlist-medley-song-title"
                } else {
                    "wishlist-issue-title-row"
                }>
                    <div class=if compact { "wishlist-medley-song-title-text" } else { "wishlist-issue-title" }>
                        {if compact {
                            view! { <h3>{move || item.get().title}</h3> }.into_any()
                        } else {
                            view! { <h1>{move || item.get().title}</h1> }.into_any()
                        }}
                        <span class:wishlist-medley-song-title-meta=compact>
                            <Show when=move || item.get().artist.is_some()>
                                <span class:wishlist-artist=compact data-testid=artist_test_id>
                                    {move || item.get().artist}
                                </span>
                            </Show>
                            <Show when=move || compact && can_edit>
                                <EditIconButton
                                    label=Signal::derive(move || tr!("wishlist-edit-song-details"))
                                    test_id=edit_test_id
                                    on_click=Callback::new(move |_| {
                                        reset();
                                        editing.set(true);
                                    })
                                />
                            </Show>
                        </span>
                    </div>
                    <Show when=move || !compact && can_edit>
                        <EditIconButton
                            label=Signal::derive(move || tr!("wishlist-edit-song-details"))
                            test_id=edit_test_id
                            on_click=Callback::new(move |_| {
                                reset();
                                editing.set(true);
                            })
                        />
                    </Show>
                </div>
            }
        >
            <form
                class="wishlist-title-edit"
                class:wishlist-medley-song-title-edit=compact
                data-testid=form_test_id
                node_ref=form_ref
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
