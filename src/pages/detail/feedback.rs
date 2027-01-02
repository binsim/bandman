use crate::components::avatar::{member_avatar_style, member_initials};
use crate::{
    components::option_picker::{OptionPicker, SelectOption},
    models::{Member, WishlistCategory, WishlistFeedback, WishlistItem},
    pages::wishlist::grouping::category_label,
};
use leptos::prelude::*;
use leptos_fluent::tr;

fn feedback_options(is_medley: bool, has_own_feedback: bool) -> Vec<SelectOption> {
    let mut options = Vec::new();
    if has_own_feedback {
        options.push(SelectOption {
            id: String::new(),
            label: tr!("wishlist-feedback-none").to_string(),
            test_id: "wishlist-feedback-option-none".to_string(),
        });
    }
    let mut categories = vec![WishlistCategory::Song];
    if is_medley {
        categories.extend([
            WishlistCategory::OtherOrdering,
            WishlistCategory::NotFitMedley,
        ]);
    } else {
        categories.extend([WishlistCategory::Medley, WishlistCategory::Try]);
    }
    categories.push(WishlistCategory::Unplayable);
    options.extend(categories.into_iter().map(|category| SelectOption {
        id: category.to_string(),
        label: category_label(category),
        test_id: format!("wishlist-feedback-option-{category}"),
    }));
    options
}

#[component]
pub(super) fn FeedbackControl(
    item: RwSignal<WishlistItem>,
    items: RwSignal<Vec<WishlistItem>>,
    current_member: Member,
    #[prop(optional)] expandable: bool,
    #[prop(optional)] collapse_others: bool,
) -> impl IntoView {
    let initial_item = item.get_untracked();
    let is_medley = initial_item.medley_id.is_some();
    let member_id = current_member.id;
    let member_name = current_member.name;
    let selected = RwSignal::new(
        initial_item
            .feedback
            .iter()
            .find(|feedback| feedback.member_id == member_id)
            .map(|feedback| feedback.category),
    );
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let reviews_open = RwSignal::new(false);
    let other_reviews = Memo::new(move |_| {
        item.get()
            .feedback
            .into_iter()
            .filter(|feedback| feedback.member_id != member_id)
            .collect::<Vec<_>>()
    });
    let review_count = Memo::new(move |_| item.get().feedback.len());
    let save_feedback = Callback::new(move |category_id: String| {
        if pending.get_untracked() {
            return;
        }
        let category = category_id.parse::<WishlistCategory>().ok();
        selected.set(category);
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match crate::pages::wishlist::api::wishlist_set_feedback(
                item.get_untracked().id,
                category,
            )
            .await
            {
                Ok(feedback) => {
                    item.update(|item| {
                        item.feedback
                            .retain(|existing| existing.member_id != member_id);
                        if let Some(feedback) = feedback {
                            item.feedback.push(feedback);
                            item.feedback.sort_by(|left, right| {
                                left.member_name
                                    .to_lowercase()
                                    .cmp(&right.member_name.to_lowercase())
                            });
                        }
                    });
                    let updated = item.get_untracked();
                    items.update(|items| {
                        if let Some(entry) = items.iter_mut().find(|entry| entry.id == updated.id) {
                            entry.feedback = updated.feedback;
                        }
                    });
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });

    view! {
        <div
            class="feedback-inline"
            class:is-collapsed=move || collapse_others && !reviews_open.get()
            data-testid="wishlist-feedback-popup"
        >
            <ul
                class="review-list"
                class:is-compact=expandable
                data-testid="wishlist-review-list"
            >
                <Show when=move || !expandable>
                    <For
                        each=move || other_reviews.get()
                        key=|feedback| feedback.member_id
                        children=move |feedback| {
                            view! { <ReviewItem feedback/> }
                        }
                    />
                </Show>
                <li class="review-item is-own" data-testid="wishlist-review-item">
                    <span class="review-avatar" style=member_avatar_style(&member_name) aria-hidden="true">{member_initials(&member_name)}</span>
                    <span class="review-member">{member_name.clone()}</span>
                    <OptionPicker
                        options=Signal::derive(move || {
                            feedback_options(is_medley, selected.get().is_some())
                        })
                        selected_id=Signal::derive(move || {
                            selected.get().map(|category| category.to_string()).unwrap_or_default()
                        })
                        disabled=Signal::derive(move || pending.get())
                        on_select=save_feedback
                        trigger_label=Signal::derive(move || {
                            selected
                                .get()
                                .map(category_label)
                                .unwrap_or_else(|| tr!("wishlist-feedback-choose").to_string())
                        })
                        trigger_test_id="wishlist-feedback-select"
                        quiet=true
                    />
                </li>
            </ul>
            <Show when=move || collapse_others && !other_reviews.get().is_empty()>
                <button
                    class="reviews-toggle"
                    type="button"
                    aria-expanded=move || reviews_open.get().to_string()
                    data-testid="wishlist-reviews-toggle"
                    on:click=move |_| reviews_open.update(|open| *open = !*open)
                >
                    {move || {
                        tr!(
                            "wishlist-medley-reviews-toggle",
                            {"count" => other_reviews.get().len().to_string()}
                        )
                    }}
                </button>
            </Show>
            <Show when=move || expandable && !other_reviews.get().is_empty()>
                <button
                    class="medley-reviews-toggle"
                    type="button"
                    aria-expanded=move || reviews_open.get().to_string()
                    data-testid="wishlist-medley-reviews-toggle"
                    on:click=move |_| reviews_open.update(|open| *open = !*open)
                >
                    {move || tr!("wishlist-medley-reviews-toggle", {"count" => review_count.get().to_string()})}
                </button>
                <Show when=move || reviews_open.get()>
                    <ul class="review-list is-compact" data-testid="wishlist-medley-other-reviews">
                        <For
                            each=move || other_reviews.get()
                            key=|feedback| feedback.member_id
                            children=move |feedback| {
                                view! { <ReviewItem feedback/> }
                            }
                        />
                    </ul>
                </Show>
            </Show>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </div>
    }
}

#[component]
fn ReviewItem(feedback: WishlistFeedback) -> impl IntoView {
    let initial = member_initials(&feedback.member_name);
    let avatar_style = member_avatar_style(&feedback.member_name);
    let label = category_label(feedback.category);
    view! {
        <li class="review-item" data-testid="wishlist-review-item">
            <span class="review-avatar" style=avatar_style aria-hidden="true">{initial}</span>
            <span class="review-member">{feedback.member_name}</span>
            <span class="review-status">{label}</span>
        </li>
    }
}
