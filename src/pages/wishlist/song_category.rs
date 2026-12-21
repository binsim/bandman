use super::api::wishlist_move_category;
use crate::{
    components::option_picker::{OptionPicker, SelectOption},
    models::{SongCategory, SongMetadataOptions, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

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
pub(super) fn SongCategoryField(
    item: RwSignal<WishlistItem>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let error = RwSignal::new(Option::<String>::None);
    let select_options = Signal::derive(move || category_options(&options.get()));
    let selected_id = Signal::derive(move || {
        item.get()
            .song_category
            .map(|category| category.id.to_string())
            .unwrap_or_default()
    });
    let trigger_label = Signal::derive(move || category_name(&item.get().song_category));
    let on_select = Callback::new(move |category_id: String| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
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
        <section class="wishlist-issue-sidebar-section wishlist-song-category-panel" data-testid="wishlist-song-category-panel">
            <header>
                <h2>{move || tr!("wishlist-song-category")}</h2>
            </header>
            <OptionPicker
                options=select_options
                selected_id
                disabled=Signal::derive(move || pending.get())
                on_select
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
pub(super) fn MedleyCategoryField(
    items: RwSignal<Vec<WishlistItem>>,
    medley_id: uuid::Uuid,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let error = RwSignal::new(Option::<String>::None);
    let songs = Memo::new(move |_| {
        let mut songs: Vec<_> = items
            .get()
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        songs.sort_by_key(|item| item.medley_position);
        songs
    });
    let select_options = Signal::derive(move || category_options(&options.get()));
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
        if pending.get() {
            return;
        }
        let Some(item_id) = songs.get_untracked().first().map(|item| item.id) else {
            return;
        };
        pending.set(true);
        error.set(None);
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
        <section class="wishlist-issue-sidebar-section wishlist-song-category-panel" data-testid="wishlist-song-category-panel">
            <header>
                <h2>{move || tr!("wishlist-song-category")}</h2>
            </header>
            <OptionPicker
                options=select_options
                selected_id
                disabled=Signal::derive(move || pending.get())
                on_select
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
