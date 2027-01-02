use super::medley::medley_songs;
use super::page::program_return_path;
use crate::components::{
    icons::GearIcon,
    label_picker::{LabelOption, LabelPicker},
    option_picker::{OptionPicker, SelectOption},
    split_button::{SplitAction, SplitButton},
};
use crate::models::{SongCategory, SongLabel, SongMetadataOptions, WishlistItem};
use crate::pages::wishlist::api::{
    wishlist_move_category, wishlist_move_medley_to_program, wishlist_move_to_program,
    wishlist_update_medley_labels, wishlist_update_song_labels,
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

pub(super) fn apply_saved_song(item: RwSignal<WishlistItem>, mut updated: WishlistItem) {
    let existing = item.get_untracked();
    updated.medley_id = existing.medley_id;
    updated.medley_position = existing.medley_position;
    updated.medley_size = existing.medley_size;
    updated.medley_created_by_id = existing.medley_created_by_id;
    updated.medley_created_by = existing.medley_created_by;
    updated.medley_name = existing.medley_name;
    updated.medley_description = existing.medley_description;
    updated.description = existing.description;
    updated.medley_category = existing.medley_category;
    updated.medley_labels = existing.medley_labels;
    updated.feedback = existing.feedback;
    updated.plan_only = existing.plan_only;
    updated.on_plan = existing.on_plan;
    if existing.medley_id.is_some() {
        updated.status = existing.status;
    }
    item.set(updated);
}

/// Button with confirmation that moves a song or a whole medley into the program.
#[component]
pub(super) fn MoveToProgramButton(
    name: Signal<String>,
    is_medley: bool,
    id: uuid::Uuid,
    #[prop(optional, into)] disabled: Signal<bool>,
    medley_href: Option<String>,
) -> impl IntoView {
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let confirming = RwSignal::new(false);
    let navigate = use_navigate();
    let return_path = program_return_path();
    let medley_href = StoredValue::new(medley_href);
    let blocked = Signal::derive(move || pending.get() || disabled.get());
    let open_confirm = move || {
        if blocked.get_untracked() {
            return;
        }
        error.set(None);
        confirming.set(true);
    };
    let confirm_navigate = navigate.clone();
    let on_confirm = Callback::new(move |_: ()| {
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        error.set(None);
        let navigate = confirm_navigate.clone();
        leptos::task::spawn_local(async move {
            let result = if is_medley {
                wishlist_move_medley_to_program(id).await
            } else {
                wishlist_move_to_program(id).await
            };
            match result {
                Ok(()) => navigate(return_path, Default::default()),
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });
    view! {
        <Show
            when=move || medley_href.get_value().is_some()
            fallback=move || view! {
                <button
                    class="btn btn-primary btn-sm program-button"
                    type="button"
                    data-testid="wishlist-move-to-program"
                    disabled=move || blocked.get()
                    on:click=move |_| open_confirm()
                >
                    {move || tr!("wishlist-move-to-program")}
                </button>
            }
        >
            <SplitButton
                label=Signal::derive(move || tr!("wishlist-move-to-program").to_string())
                disabled=blocked
                actions=Signal::derive(move || {
                    vec![SplitAction {
                        id: "medley".to_string(),
                        label: tr!("wishlist-add-to-medley").to_string(),
                        description: Some(tr!("wishlist-create-medley-from-song").to_string()),
                        test_id: "wishlist-create-medley-from-song".to_string(),
                    }]
                })
                on_action=Callback::new({
                    let navigate = navigate.clone();
                    move |_| {
                        if blocked.get_untracked() {
                            return;
                        }
                        if let Some(href) = medley_href.get_value() {
                            navigate(&href, Default::default());
                        }
                    }
                })
                on_primary=Callback::new(move |_| open_confirm())
                primary_test_id="wishlist-move-to-program"
                menu_test_id="wishlist-finish-more"
                menu_label=Signal::derive(move || tr!("split-button-more").to_string())
            />
        </Show>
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
    #[prop(optional)] error: Option<RwSignal<Option<String>>>,
    on_change: Callback<Vec<uuid::Uuid>>,
) -> impl IntoView {
    let error = error.unwrap_or_else(|| RwSignal::new(None));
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
            class="detail-sidebar-section song-labels-panel"
            data-testid="wishlist-song-labels-panel"
            aria-busy=move || pending.get().to_string()
        >
            <header>
                <h2>{move || tr!("wishlist-labels")}</h2>
                <button
                    class="icon-button label-picker-trigger"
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
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">
                    {move || error.get().unwrap_or_default()}
                </p>
            </Show>
        </section>
    }
}

fn current_label_ids(labels: &[SongLabel]) -> Vec<uuid::Uuid> {
    labels.iter().map(|label| label.id).collect()
}

#[component]
pub(super) fn SongLabelsField(
    item: RwSignal<WishlistItem>,
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let error = RwSignal::new(Option::<String>::None);
    let on_change = Callback::new(move |selected_label_ids: Vec<uuid::Uuid>| {
        if pending.get_untracked() {
            selected_ids.set(current_label_ids(&item.get_untracked().labels));
            error.set(Some(tr!("wishlist-label-save-pending")));
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_update_song_labels(item.get_untracked().id, Some(selected_label_ids))
                .await
            {
                Ok(assignment) => {
                    selected_ids.set(current_label_ids(&assignment.labels));
                    item.update(|song| {
                        song.song_category = assignment.category.clone();
                        song.labels = assignment.labels.clone();
                    });
                    on_updated.run(item.get_untracked());
                }
                Err(message) => {
                    selected_ids.set(current_label_ids(&item.get_untracked().labels));
                    error.set(Some(message.to_string()));
                }
            }
            pending.set(false);
        });
    });

    view! {
        <LabelsPanel selected_ids pending error on_change/>
    }
}

#[component]
pub(super) fn MedleyLabelsField(
    items: RwSignal<Vec<WishlistItem>>,
    medley_id: uuid::Uuid,
    selected_ids: RwSignal<Vec<uuid::Uuid>>,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let error = RwSignal::new(Option::<String>::None);
    let current_ids = move || {
        medley_songs(&items.get_untracked(), medley_id)
            .first()
            .map(|item| current_label_ids(&item.medley_labels))
            .unwrap_or_default()
    };
    let on_change = Callback::new(move |selected_label_ids: Vec<uuid::Uuid>| {
        if pending.get_untracked() {
            selected_ids.set(current_ids());
            error.set(Some(tr!("wishlist-label-save-pending")));
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_update_medley_labels(medley_id, Some(selected_label_ids)).await {
                Ok(assignment) => {
                    selected_ids.set(current_label_ids(&assignment.labels));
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
                    selected_ids.set(current_ids());
                    error.set(Some(message.to_string()));
                }
            }
            pending.set(false);
        });
    });

    view! {
        <LabelsPanel selected_ids pending error on_change/>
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

pub(super) fn find_category(
    options: &SongMetadataOptions,
    category_id: Option<uuid::Uuid>,
) -> Option<SongCategory> {
    options
        .categories
        .iter()
        .find(|category| Some(category.id) == category_id)
        .cloned()
}

pub(super) fn category_name(category: &Option<SongCategory>) -> String {
    category
        .as_ref()
        .map(|category| category.name.clone())
        .unwrap_or_else(|| tr!("wishlist-uncategorized").to_string())
}

#[component]
pub(super) fn CategoryPanel(
    #[prop(into)] category: Signal<Option<SongCategory>>,
    pending: RwSignal<bool>,
    #[prop(optional)] error: Option<RwSignal<Option<String>>>,
    on_select: Callback<String>,
) -> impl IntoView {
    let error = error.unwrap_or_else(|| RwSignal::new(None));
    let selected_id = Signal::derive(move || {
        category
            .get()
            .map(|category| category.id.to_string())
            .unwrap_or_default()
    });
    let trigger_label = Signal::derive(move || category_name(&category.get()));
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
        <section class="detail-sidebar-section song-category-panel" data-testid="wishlist-song-category-panel">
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
                <p class="form-error" role="alert">
                    {move || error.get().unwrap_or_default()}
                </p>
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
    let category = Signal::derive(move || item.get().song_category);
    let on_select = Callback::new(move |category_id: String| {
        let parsed = uuid::Uuid::parse_str(&category_id).ok();
        pending.set(true);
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
        <CategoryPanel category pending error on_select/>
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
    let category = Signal::derive(move || {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_category.clone())
    });
    let on_select = Callback::new(move |category_id: String| {
        let parsed = uuid::Uuid::parse_str(&category_id).ok();
        let Some(item_id) = songs.get_untracked().first().map(|item| item.id) else {
            return;
        };
        pending.set(true);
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
        <CategoryPanel category pending error on_select/>
    }
}
