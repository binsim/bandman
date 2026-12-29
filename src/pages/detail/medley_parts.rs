use super::feedback::FeedbackControl;
use super::song_information::SongInformationPanel;
use super::song_title::SongTitleEditor;
use crate::pages::wishlist::api::wishlist_rename_medley;
use crate::pages::wishlist::medley::{medley_error_message, medley_name_taken};
use crate::{
    components::{
        dismissible::listen_dismiss, icons::EditIconButton, inline_edit::focus_first_field,
    },
    models::{Member, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn MedleyTitleEditor(
    medley_id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    name: Memo<String>,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let draft = RwSignal::new(name.get_untracked());
    let error = RwSignal::new(Option::<String>::None);
    let form_ref = NodeRef::<leptos::html::Form>::new();
    let reset = move || {
        draft.set(name.get_untracked());
        error.set(None);
        editing.set(false);
    };
    let save = Callback::new(move |_: ()| {
        if pending.get() || !editing.get() || draft.get().trim().is_empty() {
            return;
        }
        let new_name = draft.get().trim().to_string();
        if new_name == name.get_untracked() {
            editing.set(false);
            return;
        }
        if medley_name_taken(&items.get_untracked(), &new_name, Some(medley_id)) {
            error.set(Some(tr!("wishlist-duplicate-medley")));
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_rename_medley(medley_id, new_name.clone()).await {
                Ok(()) => {
                    items.update(|items| {
                        for item in items
                            .iter_mut()
                            .filter(|item| item.medley_id == Some(medley_id))
                        {
                            item.medley_name = Some(new_name.clone());
                        }
                    });
                    editing.set(false);
                }
                Err(message) => error.set(Some(medley_error_message(message))),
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

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class="wishlist-issue-title-row">
                    <div class="wishlist-issue-title">
                        <h1 data-testid="wishlist-open-medley-details">{move || name.get()}</h1>
                    </div>
                    <EditIconButton
                        label=Signal::derive(move || tr!("wishlist-edit-medley-details"))
                        test_id="wishlist-detail-edit"
                        on_click=Callback::new(move |_| {
                            reset();
                            editing.set(true);
                        })
                    />
                </div>
            }
        >
            <form
                class="wishlist-title-edit wishlist-medley-name-edit"
                data-testid="wishlist-medley-edit-form"
                node_ref=form_ref
                on:submit=move |event| {
                    event.prevent_default();
                    save.run(());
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
                    data-testid="medley-name-edit"
                    maxlength="120"
                    required
                    aria-label=move || tr!("wishlist-medley-name")
                    prop:value=move || draft.get()
                    on:input=move |event| draft.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </Show>
    }
}

#[component]
pub(super) fn MedleySongEntry(
    item: WishlistItem,
    items: RwSignal<Vec<WishlistItem>>,
    current_member: Member,
    in_program: bool,
) -> impl IntoView {
    let song_id = item.id;
    let song = RwSignal::new(item);
    Effect::new(move |_| {
        if let Some(updated) = items.get().into_iter().find(|entry| entry.id == song_id) {
            song.set(updated);
        }
    });
    let info_pending = RwSignal::new(false);
    let title_editing = RwSignal::new(false);
    let on_info_updated = Callback::new(move |updated: WishlistItem| {
        items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == updated.id) {
                *item = updated;
            }
        });
    });
    view! {
        <li
            class="wishlist-medley-detail-song"
            data-song-name=move || song.get().title
        >
            <div class="wishlist-medley-detail-song-heading">
                <span class="wishlist-medley-song-number">
                    {move || song.get().medley_position.unwrap_or_default() + 1}
                </span>
                <SongTitleEditor
                    item=song
                    can_edit=true
                    editing=title_editing
                    pending=info_pending
                    on_updated=on_info_updated
                    compact=true
                />
            </div>
            <SongInformationPanel
                item=song
                can_edit=true
                pending=info_pending
                on_updated=on_info_updated
                compact=true
            />
            <Show when=move || !in_program>
                <FeedbackControl
                    item=song
                    items
                    current_member=current_member.clone()
                    expandable=true
                />
            </Show>
        </li>
    }
}
