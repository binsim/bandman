use super::{
    api::{
        wishlist_disband_medley, wishlist_list, wishlist_rename_medley, wishlist_update_medley,
        wishlist_update_medley_labels,
    },
    grouping::sort_wishlist_items,
    medley::{MedleyNewSongForm, WishlistSongPicker},
    song_category::MedleyCategoryField,
    song_information::SongInformationPanel,
    wishlist_feedback_form::WishlistFeedbackControl,
};
use crate::{
    components::{
        edit_icon::EditIcon,
        inline_edit::{focus_first_field, pointer_outside},
        label_picker::{LabelOption, LabelPicker},
    },
    models::{
        Member, MemberRole, SongMetadataOptions, SongMetadataSelection, WishlistFeedback,
        WishlistItem,
    },
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use std::cell::Cell;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
thread_local! {
    static SONG_DRAG_GENERATION: Cell<u32> = const { Cell::new(0) };
}

fn bump_song_drag_generation() -> u32 {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        SONG_DRAG_GENERATION.with(|generation| {
            let next = generation.get().wrapping_add(1);
            generation.set(next);
            next
        })
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        0
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn song_drag_generation() -> u32 {
    SONG_DRAG_GENERATION.with(Cell::get)
}

fn medley_songs(items: &[WishlistItem], medley_id: uuid::Uuid) -> Vec<WishlistItem> {
    let mut songs: Vec<_> = items
        .iter()
        .filter(|item| item.medley_id == Some(medley_id))
        .cloned()
        .collect();
    songs.sort_by_key(|item| item.medley_position);
    songs
}

fn move_song(ids: &mut [uuid::Uuid], song_id: uuid::Uuid, delta: isize) {
    let Some(index) = ids.iter().position(|id| *id == song_id) else {
        return;
    };
    let target = index as isize + delta;
    if target < 0 || target >= ids.len() as isize {
        return;
    }
    ids.swap(index, target as usize);
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn layout_origin(element: &web_sys::HtmlElement) -> (i32, i32) {
    use wasm_bindgen::JsCast;

    let mut x = 0;
    let mut y = 0;
    let mut current = Some(element.clone());
    while let Some(node) = current {
        x += node.offset_left();
        y += node.offset_top();
        current = node
            .offset_parent()
            .and_then(|parent| parent.dyn_into::<web_sys::HtmlElement>().ok());
    }
    if let Some(window) = web_sys::window() {
        x -= window.scroll_x().unwrap_or(0.0) as i32;
        y -= window.scroll_y().unwrap_or(0.0) as i32;
    }
    (x, y)
}

fn song_row_origin(song_id: uuid::Uuid) -> Option<(i32, i32)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use wasm_bindgen::JsCast;

        let document = web_sys::window()?.document()?;
        let row = document
            .query_selector(&format!("[data-medley-edit-song-id=\"{song_id}\"]"))
            .ok()
            .flatten()?
            .dyn_into::<web_sys::HtmlElement>()
            .ok()?;
        Some(layout_origin(&row))
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = song_id;
        None
    }
}

fn dragged_song_insert_index(y: i32, dragging: uuid::Uuid) -> Option<usize> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let document = web_sys::window()?.document()?;
        let list = document
            .query_selector(".wishlist-medley-edit-list")
            .ok()
            .flatten()?;
        let mut insert_index = 0;
        let mut child = list.first_element_child();
        let pointer_y = f64::from(y);
        use wasm_bindgen::JsCast;
        while let Some(row) = child {
            child = row.next_element_sibling();
            let Some(song_id) = row
                .get_attribute("data-medley-edit-song-id")
                .and_then(|value| uuid::Uuid::parse_str(&value).ok())
            else {
                continue;
            };
            if song_id == dragging {
                continue;
            }
            let row = row.dyn_into::<web_sys::HtmlElement>().ok()?;
            let (_, top) = layout_origin(&row);
            if pointer_y > f64::from(top) + f64::from(row.offset_height()) / 2.0 {
                insert_index += 1;
            }
        }
        Some(insert_index)
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (y, dragging);
        None
    }
}

fn move_song_to_index(ids: &mut Vec<uuid::Uuid>, song_id: uuid::Uuid, to_index: usize) {
    let Some(from_index) = ids.iter().position(|id| *id == song_id) else {
        return;
    };
    if from_index == to_index {
        return;
    }
    let song_id = ids.remove(from_index);
    ids.insert(to_index.min(ids.len()), song_id);
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn song_row_layout_top(song_id: uuid::Uuid) -> Option<f64> {
    song_row_origin(song_id).map(|(_, top)| f64::from(top))
}

fn song_row_tops() -> Vec<(uuid::Uuid, f64)> {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return Vec::new();
        };
        let Some(list) = document
            .query_selector(".wishlist-medley-edit-list")
            .ok()
            .flatten()
        else {
            return Vec::new();
        };
        let mut tops = Vec::new();
        let mut child = list.first_element_child();
        while let Some(row) = child {
            child = row.next_element_sibling();
            let Some(song_id) = row
                .get_attribute("data-medley-edit-song-id")
                .and_then(|value| uuid::Uuid::parse_str(&value).ok())
            else {
                continue;
            };
            tops.push((song_id, row.get_bounding_client_rect().top()));
        }
        tops
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        Vec::new()
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|media| media.matches())
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn set_song_row_shift(song_id: uuid::Uuid, shift: f64, animate: bool) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(row) = document
        .query_selector(&format!("[data-medley-edit-song-id=\"{song_id}\"]"))
        .ok()
        .flatten()
    else {
        return;
    };
    if row.class_list().contains("is-pointer-dragging") {
        return;
    }
    if animate {
        let _ = row.set_attribute(
            "style",
            &format!(
                "transition: transform 200ms cubic-bezier(0.2, 0.8, 0.2, 1); transform: translate3d(0, {shift}px, 0);"
            ),
        );
    } else {
        let _ = row.set_attribute(
            "style",
            &format!("transition: none; transform: translate3d(0, {shift}px, 0);"),
        );
    }
}

fn clear_song_row_shifts() {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(list) = document
            .query_selector(".wishlist-medley-edit-list")
            .ok()
            .flatten()
        else {
            return;
        };
        let mut child = list.first_element_child();
        while let Some(row) = child {
            child = row.next_element_sibling();
            let _ = row.remove_attribute("style");
        }
    }
}

fn update_dragged_preview(song_id: uuid::Uuid, pointer_y: i32, grab_y: i32) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(row) = document
            .query_selector(&format!("[data-medley-edit-song-id=\"{song_id}\"]"))
            .ok()
            .flatten()
        else {
            return;
        };
        let Some((_, origin_y)) = song_row_origin(song_id) else {
            return;
        };
        let _ = row.set_attribute(
            "style",
            &format!(
                "transform: translate3d(0, {}px, 0);",
                pointer_y - grab_y - origin_y
            ),
        );
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (song_id, pointer_y, grab_y);
    }
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn queue_microtask(callback: impl FnOnce() + 'static) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = wasm_bindgen::closure::Closure::once_into_js(callback);
    window.queue_microtask(callback.unchecked_ref());
}

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
fn request_animation_frame(callback: impl FnOnce() + 'static) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = wasm_bindgen::closure::Closure::once_into_js(callback);
    let _ = window.request_animation_frame(callback.unchecked_ref());
}

fn animate_song_reorder(previous: Vec<(uuid::Uuid, f64)>, dragging: Option<uuid::Uuid>) {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        if previous.is_empty() || prefers_reduced_motion() {
            return;
        }
        let generation = song_drag_generation();
        queue_microtask(move || {
            if song_drag_generation() != generation {
                return;
            }
            let mut moved = Vec::new();
            for (song_id, old_top) in previous {
                if dragging == Some(song_id) {
                    continue;
                }
                let Some(new_top) = song_row_layout_top(song_id) else {
                    continue;
                };
                let delta = old_top - new_top;
                if delta.abs() > 0.5 {
                    set_song_row_shift(song_id, delta, false);
                    moved.push(song_id);
                }
            }
            request_animation_frame(move || {
                if song_drag_generation() != generation {
                    return;
                }
                for song_id in moved {
                    set_song_row_shift(song_id, 0.0, true);
                }
            });
        });
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        let _ = (previous, dragging);
    }
}

#[component]
pub(super) fn WishlistMedleyDetail(
    id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    member: Member,
) -> impl IntoView {
    let songs = Memo::new(move |_| medley_songs(&items.get(), id));
    let medley_name = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default()
    });
    let created_by = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_created_by.clone())
    });
    let can_edit = member.role == MemberRole::Admin
        || songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by_id)
            == Some(member.id);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let editing_name = RwSignal::new(false);
    let editing_songs = RwSignal::new(false);
    let confirm_disband = RwSignal::new(false);
    let navigate = use_navigate();
    let member_store = StoredValue::new(member.clone());
    let discussion_initial = member
        .name
        .chars()
        .next()
        .unwrap_or('B')
        .to_uppercase()
        .to_string();
    let feedback_member_id = member.id;
    let on_feedback_changed = Callback::new(
        move |(item_id, feedback): (uuid::Uuid, Option<WishlistFeedback>)| {
            items.update(|items| {
                if let Some(item) = items.iter_mut().find(|item| item.id == item_id) {
                    item.feedback
                        .retain(|entry| entry.member_id != feedback_member_id);
                    if let Some(feedback) = feedback {
                        item.feedback.push(feedback);
                    }
                }
            });
        },
    );
    let disband = Callback::new({
        let navigate = navigate.clone();
        move |_: ()| {
            if pending.get() {
                return;
            }
            pending.set(true);
            error.set(None);
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match wishlist_disband_medley(id).await {
                    Ok(()) => navigate("/wishlist", Default::default()),
                    Err(message) => error.set(Some(message.to_string())),
                }
                pending.set(false);
            });
        }
    });

    view! {
        <a class="wishlist-detail-back" href="/wishlist">{move || tr!("wishlist-back-to-board")}</a>
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
        <header class="wishlist-issue-heading">
            <div class="wishlist-issue-state-line">
                <span class="wishlist-issue-state" data-testid="wishlist-issue-open">
                    <span aria-hidden="true"></span>
                    {move || tr!("wishlist-issue-open")}
                </span>
                <Show when=move || created_by.get().is_some()>
                    <span>{move || tr!("wishlist-medley-created-by", {"name" => created_by.get().unwrap_or_default()})}</span>
                </Show>
            </div>
            <MedleyTitleEditor
                medley_id=id
                items
                name=medley_name
                editing=editing_name
                pending
            />
        </header>
        <div class="wishlist-issue-layout wishlist-medley-detail" data-testid="wishlist-medley-detail">
            <div class="wishlist-issue-main">
                <Show
                    when=move || editing_songs.get()
                    fallback=move || view! {
                        <section class="wishlist-issue-comment wishlist-medley-songs-panel" data-testid="wishlist-medley">
                            <header class="wishlist-issue-comment-header">
                                <strong>{move || tr!("wishlist-medley-songs-title")}</strong>
                                <button
                                    class="wishlist-icon-button"
                                    type="button"
                                    aria-label=move || tr!("wishlist-medley-edit")
                                    title=move || tr!("wishlist-medley-edit")
                                    data-testid="medley-edit-button"
                                    on:click=move |_| editing_songs.set(true)
                                    disabled=move || pending.get()
                                >
                                    <EditIcon />
                                </button>
                            </header>
                            <div class="wishlist-issue-comment-body">
                                <ol class="wishlist-medley-songs">
                                    <For
                                        each=move || songs.get()
                                        key=|item| (item.id, item.medley_position)
                                        children=move |item| {
                                            view! {
                                                <MedleySongEntry
                                                    item
                                                    items
                                                    current_member=member_store.get_value()
                                                    on_feedback_changed
                                                />
                                            }
                                        }
                                    />
                                </ol>
                            </div>
                        </section>
                    }
                >
                    <MedleySongsEditor
                        medley_id=id
                        items
                        songs
                        pending
                        editing=editing_songs
                    />
                </Show>
                <div class="wishlist-issue-timeline-row">
                    <span class="wishlist-issue-avatar wishlist-issue-timeline-avatar" aria-hidden="true">
                        {discussion_initial.clone()}
                    </span>
                    <section class="wishlist-issue-comment wishlist-discussion-panel" data-testid="wishlist-discussion-panel">
                        <header class="wishlist-issue-comment-header">
                            <strong>{move || tr!("wishlist-discussion-title")}</strong>
                        </header>
                        <div class="wishlist-issue-comment-body">
                            <p class="muted">{move || tr!("wishlist-discussion-unavailable")}</p>
                        </div>
                    </section>
                </div>
            </div>
            <aside class="wishlist-issue-sidebar">
                <MedleyCategoryField items medley_id=id pending/>
                <MedleyLabelsPanel items medley_id=id pending/>
                <section class="wishlist-issue-sidebar-section wishlist-pdf-panel" data-testid="wishlist-pdf-panel">
                    <header>
                        <h2>{move || tr!("wishlist-pdf-title")}</h2>
                    </header>
                    <p class="muted">{move || tr!("wishlist-pdf-unavailable")}</p>
                </section>
                <Show when=move || can_edit>
                    <section class="wishlist-issue-sidebar-section wishlist-delete-panel">
                        <button
                            class="btn btn-ghost btn-danger btn-sm wishlist-delete-button"
                            type="button"
                            data-testid="medley-delete-button"
                            on:click=move |_| confirm_disband.set(true)
                            disabled=move || pending.get()
                        >
                            {move || tr!("wishlist-medley-disband")}
                        </button>
                    </section>
                </Show>
            </aside>
        </div>
        <Show when=move || confirm_disband.get()>
            <div class="admin-delete-backdrop">
                <section
                    class="admin-delete-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("wishlist-medley-disband-title")
                >
                    <div class="admin-delete-dialog-content">
                        <h2>{move || tr!("wishlist-medley-disband-title")}</h2>
                        <p>{move || tr!("wishlist-medley-disband-confirm", {"name" => medley_name.get()})}</p>
                        <div class="admin-delete-dialog-actions">
                            <button
                                class="btn btn-ghost btn-danger btn-sm"
                                type="button"
                                on:click=move |_| disband.run(())
                                disabled=move || pending.get()
                                data-testid="medley-confirm-delete-button"
                            >
                                {move || tr!("wishlist-medley-disband")}
                            </button>
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                on:click=move |_| confirm_disband.set(false)
                                disabled=move || pending.get()
                                data-testid="medley-cancel-delete-button"
                            >
                                {move || tr!("admin-cancel")}
                            </button>
                        </div>
                    </div>
                </section>
            </div>
        </Show>
    }
}

#[component]
fn MedleyTitleEditor(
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
    let outside_listener = window_event_listener(leptos::ev::pointerdown, move |event| {
        if editing.get() && !pending.get() && pointer_outside(&event, form_ref) {
            save.run(());
        }
    });
    on_cleanup(move || outside_listener.remove());

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class="wishlist-issue-title-row">
                    <div class="wishlist-issue-title">
                        <h1 data-testid="wishlist-open-medley-details">{move || name.get()}</h1>
                    </div>
                    <button
                        class="wishlist-icon-button"
                        type="button"
                        aria-label=move || tr!("wishlist-edit-medley-details")
                        title=move || tr!("wishlist-edit-medley-details")
                        data-testid="wishlist-detail-edit"
                        on:click=move |_| {
                            reset();
                            editing.set(true);
                        }
                    >
                        <EditIcon />
                    </button>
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
fn MedleySongEntry(
    item: WishlistItem,
    items: RwSignal<Vec<WishlistItem>>,
    current_member: Member,
    on_feedback_changed: Callback<(uuid::Uuid, Option<WishlistFeedback>)>,
) -> impl IntoView {
    let song_id = item.id;
    let title = item.title.clone();
    let artist = item.artist.clone();
    let show_artist = artist.clone();
    let song = RwSignal::new(item);
    Effect::new(move |_| {
        if let Some(updated) = items.get().into_iter().find(|entry| entry.id == song_id) {
            song.set(updated);
        }
    });
    let info_pending = RwSignal::new(false);
    let on_info_updated = Callback::new(move |mut updated: WishlistItem| {
        items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == updated.id) {
                updated.medley_id = item.medley_id;
                updated.medley_position = item.medley_position;
                updated.medley_size = item.medley_size;
                updated.medley_created_by_id = item.medley_created_by_id;
                updated.medley_created_by = item.medley_created_by.clone();
                updated.medley_name = item.medley_name.clone();
                updated.medley_category = item.medley_category.clone();
                updated.medley_labels = item.medley_labels.clone();
                updated.feedback = item.feedback.clone();
                *item = updated;
            }
        });
    });
    view! {
        <li class="wishlist-medley-detail-song" data-song-name=title.clone()>
            <div class="wishlist-medley-detail-song-heading">
                <span class="wishlist-medley-song-number">
                    {move || song.get().medley_position.unwrap_or_default() + 1}
                </span>
                <h3>{title.clone()}</h3>
                <Show when=move || show_artist.is_some()>
                    <span class="wishlist-artist">{artist.clone()}</span>
                </Show>
            </div>
            <SongInformationPanel
                item=song
                can_edit=true
                pending=info_pending
                on_updated=on_info_updated
                compact=true
            />
            <WishlistFeedbackControl
                item=song
                current_member
                on_feedback_changed
                inline=true
                expandable=true
            />
        </li>
    }
}

#[component]
fn MedleyLabelsPanel(
    items: RwSignal<Vec<WishlistItem>>,
    medley_id: uuid::Uuid,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let metadata_options = expect_context::<RwSignal<SongMetadataOptions>>();
    let label_ids = RwSignal::new(
        medley_songs(&items.get_untracked(), medley_id)
            .first()
            .map(|item| item.medley_labels.iter().map(|label| label.id).collect())
            .unwrap_or_default(),
    );
    let label_picker_open = RwSignal::new(false);
    let save_pending = RwSignal::new(false);
    let save_error = RwSignal::new(Option::<String>::None);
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
    let save_labels = Callback::new(move |selected_label_ids: Vec<uuid::Uuid>| {
        if pending.get_untracked() {
            label_ids.set(
                medley_songs(&items.get_untracked(), medley_id)
                    .first()
                    .map(|item| item.medley_labels.iter().map(|label| label.id).collect())
                    .unwrap_or_default(),
            );
            save_error.set(Some(tr!("wishlist-label-save-pending")));
            return;
        }
        pending.set(true);
        save_pending.set(true);
        save_error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_update_medley_labels(medley_id, Some(selected_label_ids)).await {
                Ok(assignment) => {
                    label_ids.set(assignment.labels.iter().map(|label| label.id).collect());
                    items.update(|items| {
                        for item in items
                            .iter_mut()
                            .filter(|item| item.medley_id == Some(medley_id))
                        {
                            item.medley_labels = assignment.labels.clone();
                        }
                    });
                }
                Err(message) => {
                    label_ids.set(
                        medley_songs(&items.get_untracked(), medley_id)
                            .first()
                            .map(|item| item.medley_labels.iter().map(|label| label.id).collect())
                            .unwrap_or_default(),
                    );
                    save_error.set(Some(message.to_string()));
                }
            }
            save_pending.set(false);
            pending.set(false);
        });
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
                    aria-expanded=move || label_picker_open.get().to_string()
                    aria-label=move || tr!("wishlist-labels-edit")
                    title=move || tr!("wishlist-labels-edit")
                    disabled=move || pending.get() || label_options.get().is_empty()
                    data-testid="wishlist-label-picker-open"
                    on:click=move |_| label_picker_open.update(|open| *open = !*open)
                >
                    <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <circle cx="12" cy="12" r="3"/>
                        <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9c.3.6.9 1 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z"/>
                    </svg>
                </button>
            </header>
            <LabelPicker
                labels=label_options
                selected_ids=label_ids
                disabled=Signal::derive(move || pending.get())
                on_change=save_labels
                open=label_picker_open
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

#[component]
fn MedleySongsEditor(
    medley_id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    songs: Memo<Vec<WishlistItem>>,
    pending: RwSignal<bool>,
    editing: RwSignal<bool>,
) -> impl IntoView {
    let edit_song_ids = RwSignal::new(
        songs
            .get_untracked()
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
    );
    let rename_error = RwSignal::new(Option::<String>::None);
    let new_song_title = RwSignal::new(Option::<String>::None);
    let drag_song_id = RwSignal::new(Option::<uuid::Uuid>::None);
    let drag_pointer = RwSignal::new((0, 0));
    let drag_grab = RwSignal::new((0, 0));
    let edit_songs = Memo::new(move |_| {
        let all_items = items.get();
        edit_song_ids
            .get()
            .into_iter()
            .filter_map(|song_id| all_items.iter().find(|item| item.id == song_id).cloned())
            .collect::<Vec<_>>()
    });
    let available_songs = Memo::new(move |_| {
        let selected = edit_song_ids.get();
        items
            .get()
            .into_iter()
            .filter(|item| item.medley_id.is_none() && !selected.contains(&item.id))
            .collect::<Vec<_>>()
    });
    let finish_drag = move || {
        bump_song_drag_generation();
        drag_song_id.set(None);
        clear_song_row_shifts();
    };
    let pointer_move = window_event_listener(leptos::ev::pointermove, move |event| {
        let Some(from) = drag_song_id.get_untracked() else {
            return;
        };
        event.prevent_default();
        drag_pointer.set((event.client_x(), event.client_y()));
        if let Some(to_index) = dragged_song_insert_index(event.client_y(), from) {
            let previous = song_row_tops();
            let before = edit_song_ids.get_untracked();
            edit_song_ids.update(|ids| move_song_to_index(ids, from, to_index));
            if edit_song_ids.get_untracked() != before {
                animate_song_reorder(previous, Some(from));
            }
        }
        let pointer_y = event.client_y();
        let (_, grab_y) = drag_grab.get_untracked();
        update_dragged_preview(from, pointer_y, grab_y);
        #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
        {
            let generation = song_drag_generation();
            queue_microtask(move || {
                if song_drag_generation() == generation && drag_song_id.get_untracked() == Some(from)
                {
                    update_dragged_preview(from, pointer_y, grab_y);
                }
            });
        }
    });
    let pointer_up = window_event_listener(leptos::ev::pointerup, move |_| finish_drag());
    on_cleanup(move || {
        pointer_move.remove();
        pointer_up.remove();
    });
    let cancel = Callback::new(move |_: ()| {
        rename_error.set(None);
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
        rename_error.set(None);
        let creator_id = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by_id);
        let creator_name = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by.clone());
        let category = songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_category.clone());
        let labels = songs
            .get_untracked()
            .first()
            .map(|item| item.medley_labels.clone())
            .unwrap_or_default();
        leptos::task::spawn_local(async move {
            match wishlist_update_medley(
                medley_id,
                ordered_ids.clone(),
                new_name.clone(),
                Some(SongMetadataSelection {
                    category_id: category.as_ref().map(|category| category.id),
                    label_ids: labels.iter().map(|label| label.id).collect(),
                }),
            )
            .await
            {
                Ok(metadata) => {
                    let song_count = ordered_ids.len() as i64;
                    items.update(|items| {
                        for item in items
                            .iter_mut()
                            .filter(|item| item.medley_id == Some(medley_id))
                        {
                            if !ordered_ids.contains(&item.id) {
                                item.medley_id = None;
                                item.medley_position = None;
                                item.medley_size = None;
                                item.medley_created_by_id = None;
                                item.medley_created_by = None;
                                item.medley_name = None;
                                item.medley_category = None;
                                item.medley_labels.clear();
                            }
                        }
                        for (position, song_id) in ordered_ids.iter().enumerate() {
                            if let Some(item) = items.iter_mut().find(|item| item.id == *song_id) {
                                item.medley_id = Some(medley_id);
                                item.medley_position = Some(position as i32);
                                item.medley_size = Some(song_count);
                                item.medley_created_by_id = creator_id;
                                item.medley_created_by = creator_name.clone();
                                item.medley_name = Some(new_name.clone());
                                item.medley_category = metadata.category.clone();
                                item.song_category = metadata.category.clone();
                                item.medley_labels = metadata.labels.clone();
                            }
                        }
                        sort_wishlist_items(items);
                    });
                    match wishlist_list().await {
                        Ok(data) => items.set(data.items),
                        Err(message) => rename_error.set(Some(medley_error_message(message))),
                    }
                    editing.set(false);
                }
                Err(message) => rename_error.set(Some(medley_error_message(message))),
            }
            pending.set(false);
        });
    };

    view! {
        <section
            class="wishlist-medley-editor"
            aria-label=move || tr!("wishlist-medley-edit")
            on:keydown=move |event: leptos::ev::KeyboardEvent| {
                if event.key() == "Escape" && !pending.get() {
                    cancel.run(());
                }
            }
        >
            <header class="wishlist-medley-editor-header">
                <h2>{move || tr!("wishlist-medley-edit")}</h2>
            </header>
            <Show when=move || rename_error.get().is_some()>
                <p class="form-error" role="alert">{move || rename_error.get().unwrap_or_default()}</p>
            </Show>
            <p class="muted wishlist-medley-edit-hint-desktop">{move || tr!("wishlist-medley-edit-hint")}</p>
            <p class="muted wishlist-medley-edit-hint-mobile">{move || tr!("wishlist-medley-edit-hint-mobile")}</p>
            <div
                class="wishlist-medley-edit-list"
                class:is-pointer-dragging=move || drag_song_id.get().is_some()
                on:pointercancel=move |_| finish_drag()
            >
                <For
                    each=move || edit_songs.get()
                    key=|item| item.id
                    children=move |item| {
                        let song_id = item.id;
                        let title = item.title.clone();
                        let artist = item.artist.clone();
                        let show_artist = artist.clone();
                        view! {
                            <div
                                class="wishlist-medley-edit-row"
                                class:is-pointer-dragging=move || drag_song_id.get() == Some(song_id)
                                data-medley-edit-song-id=song_id.to_string()
                                data-song-name=title.clone()
                            >
                                <button
                                    class="wishlist-medley-drag-handle"
                                    type="button"
                                    aria-label=move || tr!("wishlist-medley-drag-song")
                                    title=move || tr!("wishlist-medley-drag-song")
                                    data-testid="medley-drag-song-handle"
                                    disabled=move || pending.get()
                                    on:pointerdown=move |event: leptos::ev::PointerEvent| {
                                        event.prevent_default();
                                        let pointer = (event.client_x(), event.client_y());
                                        let origin = song_row_origin(song_id).unwrap_or(pointer);
                                        drag_pointer.set(pointer);
                                        drag_grab.set((pointer.0 - origin.0, pointer.1 - origin.1));
                                        bump_song_drag_generation();
                                        drag_song_id.set(Some(song_id));
                                        update_dragged_preview(
                                            song_id,
                                            pointer.1,
                                            pointer.1 - origin.1,
                                        );
                                    }
                                >
                                    "⋮⋮"
                                </button>
                                <div class="wishlist-medley-order-controls">
                                    <button
                                        class="btn btn-ghost btn-sm"
                                        type="button"
                                        aria-label=move || tr!("wishlist-medley-move-up")
                                        title=move || tr!("wishlist-medley-move-up")
                                        data-testid="medley-move-song-up"
                                        disabled=move || {
                                            pending.get()
                                                || edit_song_ids
                                                    .get()
                                                    .iter()
                                                    .position(|id| *id == song_id)
                                                    == Some(0)
                                        }
                                        on:click=move |_| {
                                            let previous = song_row_tops();
                                            edit_song_ids.update(|ids| move_song(ids, song_id, -1));
                                            animate_song_reorder(previous, None);
                                        }
                                    >
                                        "↑"
                                    </button>
                                    <button
                                        class="btn btn-ghost btn-sm"
                                        type="button"
                                        aria-label=move || tr!("wishlist-medley-move-down")
                                        title=move || tr!("wishlist-medley-move-down")
                                        data-testid="medley-move-song-down"
                                        disabled=move || {
                                            pending.get()
                                                || edit_song_ids.get().iter().position(|id| *id == song_id)
                                                    == edit_song_ids.get().len().checked_sub(1)
                                        }
                                        on:click=move |_| {
                                            let previous = song_row_tops();
                                            edit_song_ids.update(|ids| move_song(ids, song_id, 1));
                                            animate_song_reorder(previous, None);
                                        }
                                    >
                                        "↓"
                                    </button>
                                </div>
                                <span class="wishlist-medley-song-number">
                                    {move || {
                                        edit_song_ids
                                            .get()
                                            .iter()
                                            .position(|id| *id == song_id)
                                            .map(|position| position + 1)
                                            .unwrap_or_default()
                                    }}
                                </span>
                                <div class="wishlist-medley-edit-song">
                                    <h3>{title.clone()}</h3>
                                    <Show when=move || show_artist.is_some()>
                                        <span class="wishlist-artist">{artist.clone()}</span>
                                    </Show>
                                </div>
                                <button
                                    class="btn btn-ghost btn-danger btn-sm"
                                    type="button"
                                    aria-label=move || tr!("wishlist-medley-remove-song")
                                    title=move || tr!("wishlist-medley-remove-song")
                                    data-testid="medley-remove-song-button"
                                    disabled=move || pending.get()
                                    on:click=move |_| edit_song_ids.update(|ids| ids.retain(|id| *id != song_id))
                                >
                                    "×"
                                </button>
                            </div>
                        }
                    }
                />
            </div>
            <WishlistSongPicker
                candidates=available_songs
                selected_ids=edit_song_ids
                disabled=Signal::derive(move || pending.get())
                require_query=true
                on_create_new=Callback::new(move |title: String| {
                    new_song_title.set(Some(title.trim().to_string()));
                })
            />
            {move || {
                new_song_title.get().map(|title| {
                    view! {
                        <MedleyNewSongForm
                            initial_title=title
                            category_id=songs
                                .get_untracked()
                                .first()
                                .and_then(|item| {
                                    item.medley_category.as_ref().map(|category| category.id)
                                })
                            pending
                            on_created=Callback::new(move |item: WishlistItem| {
                                let song_id = item.id;
                                items.update(|items| {
                                    if !items.iter().any(|existing| existing.id == song_id) {
                                        items.push(item);
                                    }
                                    sort_wishlist_items(items);
                                });
                                edit_song_ids.update(|ids| {
                                    if !ids.contains(&song_id) {
                                        ids.push(song_id);
                                    }
                                });
                                new_song_title.set(None);
                            })
                            on_cancel=Callback::new(move |_: ()| new_song_title.set(None))
                        />
                    }
                })
            }}
            <div class="wishlist-medley-editor-actions">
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

pub(super) fn medley_error_message(message: impl ToString) -> String {
    let message = message.to_string();
    if message.contains("A medley with this name already exists") {
        tr!("wishlist-duplicate-medley")
    } else {
        message
    }
}

pub(super) fn medley_name_taken(
    items: &[WishlistItem],
    name: &str,
    except_id: Option<uuid::Uuid>,
) -> bool {
    let name = name.trim();
    items.iter().any(|item| {
        item.medley_id != except_id
            && item
                .medley_name
                .as_deref()
                .is_some_and(|existing| existing.trim().eq_ignore_ascii_case(name))
    })
}

#[cfg(test)]
mod tests {
    use super::move_song_to_index;

    #[test]
    fn move_song_to_index_can_return_to_the_middle() {
        let first = uuid::Uuid::from_u128(1);
        let second = uuid::Uuid::from_u128(2);
        let third = uuid::Uuid::from_u128(3);
        let mut ids = vec![first, second, third];

        move_song_to_index(&mut ids, first, 1);
        assert_eq!(ids, vec![second, first, third]);

        move_song_to_index(&mut ids, first, 2);
        assert_eq!(ids, vec![second, third, first]);

        move_song_to_index(&mut ids, first, 1);
        assert_eq!(ids, vec![second, first, third]);
    }
}
