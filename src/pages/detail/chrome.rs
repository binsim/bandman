use super::medley::medley_songs;
use crate::components::{
    icons::GearIcon,
    label_picker::{LabelOption, LabelPicker},
    option_picker::{OptionPicker, SelectOption},
};
use crate::models::{SongCategory, SongMetadataOptions, WishlistItem, WishlistStatus};
use crate::pages::wishlist::api::wishlist_move_category;
use leptos::prelude::*;
use leptos_fluent::tr;

pub(super) fn member_initial(name: &str) -> String {
    name.chars()
        .next()
        .unwrap_or('B')
        .to_uppercase()
        .to_string()
}

pub(super) fn apply_saved_song(item: RwSignal<WishlistItem>, mut updated: WishlistItem) {
    let existing = item.get_untracked();
    updated.medley_id = existing.medley_id;
    updated.medley_position = existing.medley_position;
    updated.medley_size = existing.medley_size;
    updated.medley_created_by_id = existing.medley_created_by_id;
    updated.medley_created_by = existing.medley_created_by;
    updated.medley_name = existing.medley_name;
    updated.medley_category = existing.medley_category;
    updated.medley_labels = existing.medley_labels;
    updated.feedback = existing.feedback;
    if existing.medley_id.is_some() {
        updated.status = existing.status;
    }
    item.set(updated);
}

pub(super) fn status_label(status: WishlistStatus, in_program: bool) -> String {
    if in_program {
        tr!("wishlist-issue-in-program").to_string()
    } else {
        match status {
            WishlistStatus::Open => tr!("wishlist-issue-open").to_string(),
            WishlistStatus::InProgress => tr!("wishlist-issue-in-progress").to_string(),
            WishlistStatus::Rejected => tr!("wishlist-issue-rejected").to_string(),
        }
    }
}

/// Status badge. Closing and reopening happens in the discussion, like a GitHub issue.
#[component]
pub(super) fn StatusControl(
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
) -> impl IntoView {
    view! {
        <Show when=move || !plan_only>
            <span
                class="wishlist-issue-state"
                class:is-in-progress=move || !in_program && status.get() == WishlistStatus::InProgress
                class:is-rejected=move || !in_program && status.get() == WishlistStatus::Rejected
                class:is-in-program=in_program
                data-testid="wishlist-issue-status"
            >
                <span aria-hidden="true"></span>
                {move || status_label(status.get(), in_program)}
            </span>
        </Show>
    }
}

/// Button with confirmation that moves a song or a whole medley into the program.
#[component]
pub(super) fn MoveToProgramButton(
    name: Signal<String>,
    is_medley: bool,
    on_confirm: Callback<()>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let confirming = RwSignal::new(false);
    view! {
        <section class="wishlist-issue-sidebar-section wishlist-program-panel">
            <button
                class="btn btn-primary btn-sm wishlist-program-button"
                type="button"
                data-testid="wishlist-move-to-program"
                disabled=move || pending.get()
                on:click=move |_| {
                    error.set(None);
                    confirming.set(true);
                }
            >
                {move || tr!("wishlist-move-to-program")}
            </button>
        </section>
        <crate::components::confirm_dialog::ConfirmDeleteDialog
            open=confirming
            pending
            title=Signal::derive(move || tr!("wishlist-move-to-program-title").to_string())
            message=Signal::derive(move || {
                if is_medley {
                    tr!("wishlist-move-medley-to-program-confirm", {"name" => name.get()})
                } else {
                    tr!("wishlist-move-to-program-confirm", {"name" => name.get()})
                }
                .to_string()
            })
            confirm_label=Signal::derive(move || tr!("wishlist-move-to-program").to_string())
            confirm_test_id="wishlist-confirm-move-to-program"
            cancel_test_id="wishlist-cancel-move-to-program"
            error=Signal::derive(move || error.get())
            on_confirm
            popup_test_id="wishlist-move-to-program-confirmation"
            dialog_test_id="wishlist-move-to-program-dialog"
        />
    }
}

#[component]
pub(super) fn LabelsPanel(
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

fn category_options(options: &SongMetadataOptions) -> Vec<SelectOption> {
    let mut values = vec![SelectOption {
        id: String::new(),
        label: tr!("wishlist-uncategorized").to_string(),
        test_id: "wishlist-move-category-uncategorized".to_string(),
    }];
    values.extend(options.categories.iter().map(|category| SelectOption {
        id: category.id.to_string(),
        label: category.name.clone(),
        test_id: format!("wishlist-move-category-{}", category.id),
    }));
    values
}

fn find_category(
    options: &SongMetadataOptions,
    category_id: Option<uuid::Uuid>,
) -> Option<SongCategory> {
    options
        .categories
        .iter()
        .find(|category| Some(category.id) == category_id)
        .cloned()
}

fn category_name(category: &Option<SongCategory>) -> String {
    category
        .as_ref()
        .map(|category| category.name.clone())
        .unwrap_or_else(|| tr!("wishlist-uncategorized").to_string())
}

#[component]
fn CategoryPanel(
    selected_id: Signal<String>,
    trigger_label: Signal<String>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_select: Callback<String>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let select_options = Signal::derive(move || category_options(&options.get()));
    let select = Callback::new(move |category_id: String| {
        if pending.get() {
            return;
        }
        error.set(None);
        on_select.run(category_id);
    });

    view! {
        <section class="wishlist-issue-sidebar-section wishlist-song-category-panel" data-testid="wishlist-song-category-panel">
            <header>
                <h2>{move || tr!("wishlist-song-category")}</h2>
            </header>
            <OptionPicker
                options=select_options
                selected_id
                disabled=Signal::derive(move || pending.get())
                on_select=select
                trigger_label
                trigger_test_id="wishlist-detail-category"
                quiet=true
            />
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

#[component]
pub(super) fn SongCategoryField(
    item: RwSignal<WishlistItem>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let error = RwSignal::new(Option::<String>::None);
    let selected_id = Signal::derive(move || {
        item.get()
            .song_category
            .map(|category| category.id.to_string())
            .unwrap_or_default()
    });
    let trigger_label = Signal::derive(move || category_name(&item.get().song_category));
    let on_select = Callback::new(move |category_id: String| {
        pending.set(true);
        let parsed = uuid::Uuid::parse_str(&category_id).ok();
        let item_id = item.get_untracked().id;
        leptos::task::spawn_local(async move {
            match wishlist_move_category(item_id, parsed).await {
                Ok(()) => {
                    let category = find_category(&options.get_untracked(), parsed);
                    item.update(|item| item.song_category = category);
                    on_updated.run(item.get_untracked());
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });

    view! {
        <CategoryPanel selected_id trigger_label pending error on_select/>
    }
}

#[component]
pub(super) fn MedleyCategoryField(
    items: RwSignal<Vec<WishlistItem>>,
    medley_id: uuid::Uuid,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let error = RwSignal::new(Option::<String>::None);
    let songs = Memo::new(move |_| medley_songs(&items.get(), medley_id));
    let selected_id = Signal::derive(move || {
        songs
            .get()
            .first()
            .and_then(|item| {
                item.medley_category
                    .as_ref()
                    .map(|category| category.id.to_string())
            })
            .unwrap_or_default()
    });
    let trigger_label = Signal::derive(move || {
        category_name(
            &songs
                .get()
                .first()
                .and_then(|item| item.medley_category.clone()),
        )
    });
    let on_select = Callback::new(move |category_id: String| {
        let Some(item_id) = songs.get_untracked().first().map(|item| item.id) else {
            return;
        };
        pending.set(true);
        let parsed = uuid::Uuid::parse_str(&category_id).ok();
        leptos::task::spawn_local(async move {
            match wishlist_move_category(item_id, parsed).await {
                Ok(()) => {
                    let category = find_category(&options.get_untracked(), parsed);
                    items.update(|items| {
                        for item in items
                            .iter_mut()
                            .filter(|item| item.medley_id == Some(medley_id))
                        {
                            item.song_category = category.clone();
                            item.medley_category = category.clone();
                        }
                    });
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });

    view! {
        <CategoryPanel selected_id trigger_label pending error on_select/>
    }
}
