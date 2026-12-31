use super::medley::medley_error_message;
use super::song_picker::MedleySongPicker;
use crate::models::{SongMetadataSelection, WishlistItem};
use crate::pages::wishlist::api::{
    wishlist_detail_list, wishlist_medley_transitions, wishlist_update_medley,
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn MedleySongsEditor(
    medley_id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    songs: Memo<Vec<WishlistItem>>,
    pending: RwSignal<bool>,
    editing: RwSignal<bool>,
    can_edit_flow: bool,
) -> impl IntoView {
    let edit_song_ids = RwSignal::new(
        songs
            .get_untracked()
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
    );
    let draft_description = RwSignal::new(
        songs
            .get_untracked()
            .first()
            .map(|item| item.medley_description.clone())
            .unwrap_or_default(),
    );
    let draft_notes = RwSignal::new(Vec::<(uuid::Uuid, String)>::new());
    let error = RwSignal::new(Option::<String>::None);
    let reload_needed = RwSignal::new(false);
    if can_edit_flow {
        leptos::task::spawn_local(async move {
            if let Ok(rows) = wishlist_medley_transitions(medley_id).await {
                let notes = edit_song_ids
                    .get_untracked()
                    .into_iter()
                    .map(|id| {
                        let body = rows
                            .iter()
                            .find(|row| row.from_item_id == id)
                            .map(|row| row.body.clone())
                            .unwrap_or_default();
                        (id, body)
                    })
                    .collect::<Vec<_>>();
                draft_notes.update(|draft| {
                    for (id, body) in notes {
                        match draft.iter_mut().find(|(song_id, _)| *song_id == id) {
                            Some(row) if row.1.is_empty() => row.1 = body,
                            Some(_) => {}
                            None => draft.push((id, body)),
                        }
                    }
                });
            }
        });
        Effect::new(move |_| {
            let ids = edit_song_ids.get();
            draft_notes.update(|rows| {
                let next = ids
                    .iter()
                    .map(|id| {
                        let body = rows
                            .iter()
                            .find(|(song_id, _)| song_id == id)
                            .map(|(_, body)| body.clone())
                            .unwrap_or_default();
                        (*id, body)
                    })
                    .collect::<Vec<_>>();
                if *rows != next {
                    *rows = next;
                }
            });
        });
    }
    let cancel = Callback::new(move |_: ()| {
        if pending.get() {
            return;
        }
        if reload_needed.get() {
            pending.set(true);
            error.set(None);
            leptos::task::spawn_local(async move {
                match wishlist_detail_list().await {
                    Ok(data) => {
                        items.set(data.items);
                        reload_needed.set(false);
                        editing.set(false);
                    }
                    Err(message) => error.set(Some(medley_error_message(message))),
                }
                pending.set(false);
            });
            return;
        }
        error.set(None);
        editing.set(false);
    });
    let save = move |_| {
        let new_name = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default();
        let ordered_ids = edit_song_ids.get();
        if new_name.is_empty() || ordered_ids.len() < 2 || pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        let category = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_category.clone());
        let labels = songs
            .get_untracked()
            .first()
            .map(|item| item.medley_labels.clone())
            .unwrap_or_default();
        let description = can_edit_flow.then(|| draft_description.get());
        let notes = can_edit_flow.then(|| {
            let drafts = draft_notes.get();
            ordered_ids
                .iter()
                .map(|song_id| {
                    drafts
                        .iter()
                        .find(|(id, _)| id == song_id)
                        .map(|(_, body)| body.clone())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
        });
        leptos::task::spawn_local(async move {
            match wishlist_update_medley(
                medley_id,
                ordered_ids.clone(),
                new_name.clone(),
                Some(SongMetadataSelection {
                    category_id: category.as_ref().map(|category| category.id),
                    label_ids: labels.iter().map(|label| label.id).collect(),
                }),
                description,
                notes,
            )
            .await
            {
                Ok(_) => match wishlist_detail_list().await {
                    Ok(data) => {
                        items.set(data.items);
                        editing.set(false);
                    }
                    Err(message) => {
                        reload_needed.set(true);
                        error.set(Some(medley_error_message(message)));
                    }
                },
                Err(message) => error.set(Some(medley_error_message(message))),
            }
            pending.set(false);
        });
    };

    view! {
        <section
            class="medley-editor"
            aria-label=move || tr!("wishlist-medley-edit")
            on:keydown=move |event: leptos::ev::KeyboardEvent| {
                if event.key() == "Escape" && !pending.get() {
                    cancel.run(());
                }
            }
        >
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <Show
                when=move || can_edit_flow
                fallback=move || {
                    view! {
                        <MedleySongPicker
                            items
                            selected_ids=edit_song_ids
                            pending
                            medley_id
                            category_id=Signal::derive(move || {
                                songs
                                    .get()
                                    .first()
                                    .and_then(|item| {
                                        item.medley_category.as_ref().map(|category| category.id)
                                    })
                            })
                            edit_details=true
                        />
                    }
                }
            >
                <MedleySongPicker
                    items
                    selected_ids=edit_song_ids
                    pending
                    medley_id
                    category_id=Signal::derive(move || {
                        songs
                            .get()
                            .first()
                            .and_then(|item| item.medley_category.as_ref().map(|category| category.id))
                    })
                    description=draft_description
                    transitions=draft_notes
                    edit_details=true
                />
            </Show>
            <div class="medley-editor-actions">
                <button
                    class="btn btn-primary btn-sm"
                    type="button"
                    on:click=save
                    disabled=move || pending.get() || edit_song_ids.get().len() < 2
                    data-testid="medley-save-button"
                >
                    {move || if pending.get() { tr!("wishlist-medley-saving-changes") } else { tr!("admin-save-changes") }}
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    on:click=move |_| cancel.run(())
                    disabled=move || pending.get()
                    data-testid="medley-cancel-button"
                >
                    {move || tr!("admin-cancel")}
                </button>
            </div>
        </section>
    }
}
