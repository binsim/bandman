use super::api::wishlist_move_category;
use crate::{
    components::option_picker::{OptionPicker, SelectOption},
    models::{SongMetadataOptions, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn SongCategoryField(
    item: RwSignal<WishlistItem>,
    pending: RwSignal<bool>,
    on_updated: Callback<WishlistItem>,
) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let error = RwSignal::new(Option::<String>::None);
    let select_options = Signal::derive(move || {
        let mut values = vec![SelectOption {
            id: String::new(),
            label: tr!("wishlist-uncategorized").to_string(),
            test_id: "wishlist-move-category-uncategorized".to_string(),
        }];
        values.extend(
            options
                .get()
                .categories
                .into_iter()
                .map(|category| SelectOption {
                    id: category.id.to_string(),
                    label: category.name,
                    test_id: format!("wishlist-move-category-{}", category.id),
                }),
        );
        values
    });
    let selected_id = Signal::derive(move || {
        item.get()
            .song_category
            .map(|category| category.id.to_string())
            .unwrap_or_default()
    });
    let trigger_label = Signal::derive(move || {
        item.get()
            .song_category
            .map(|category| category.name)
            .unwrap_or_else(|| tr!("wishlist-uncategorized").to_string())
    });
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
                    let category = options
                        .get_untracked()
                        .categories
                        .into_iter()
                        .find(|category| Some(category.id) == parsed);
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
