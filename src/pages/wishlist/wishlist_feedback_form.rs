use leptos::prelude::*;

use crate::{
    components::{
        layout::PopupModal,
        option_picker::{OptionPicker, SelectOption},
    },
    models::{Member, WishlistCategory, WishlistFeedback, WishlistItem},
};
use leptos_fluent::tr;

pub fn category_label(category: WishlistCategory) -> String {
    match category {
        WishlistCategory::Song => tr!("wishlist-category-song"),
        WishlistCategory::Medley => tr!("wishlist-category-medley"),
        WishlistCategory::Try => tr!("wishlist-category-try"),
        WishlistCategory::Unplayable => tr!("wishlist-category-unplayable"),
        WishlistCategory::OtherOrdering => tr!("wishlist-category-other-ordering"),
        WishlistCategory::NotFitMedley => tr!("wishlist-category-not-fit-medley"),
    }
}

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

fn member_initial(name: &str) -> String {
    name.chars().next().unwrap_or('B').to_uppercase().to_string()
}

#[component]
pub fn WishlistFeedbackControl(
    item: RwSignal<WishlistItem>,
    current_member: Member,
    on_feedback_changed: Callback<(uuid::Uuid, Option<WishlistFeedback>)>,
    #[prop(optional)] compact: bool,
    #[prop(optional)] inline: bool,
) -> AnyView {
    let initial_item = item.get_untracked();
    let is_medley = initial_item.medley_id.is_some();
    let member_id = current_member.id;
    let member_name = StoredValue::new(current_member.name.clone());
    let selected = RwSignal::new(
        initial_item
            .feedback
            .iter()
            .find(|feedback| feedback.member_id == member_id)
            .map(|feedback| feedback.category),
    );
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let feedback_open = RwSignal::new(false);
    let close_feedback = Callback::new(move |_: ()| {
        if !pending.get_untracked() {
            feedback_open.set(false);
        }
    });
    let save_feedback = Callback::new(move |category_id: String| {
        if pending.get_untracked() {
            return;
        }
        let category = category_id.parse::<WishlistCategory>().ok();
        selected.set(category);
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match super::api::wishlist_set_feedback(item.get_untracked().id, category).await {
                Ok(feedback) => {
                    item.update(|item| {
                        item.feedback
                            .retain(|existing| existing.member_id != member_id);
                        if let Some(feedback) = feedback.clone() {
                            item.feedback.push(feedback);
                            item.feedback.sort_by(|left, right| {
                                left.member_name
                                    .to_lowercase()
                                    .cmp(&right.member_name.to_lowercase())
                            });
                        }
                    });
                    on_feedback_changed.run((item.get_untracked().id, feedback));
                    feedback_open.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    });
    if inline {
        return view! {
            <div class="wishlist-feedback-inline" data-testid="wishlist-feedback-popup">
                <WishlistReviewList
                    item
                    member_id
                    member_name=member_name.get_value()
                    is_medley
                    selected
                    pending
                    error
                    on_select=save_feedback
                />
            </div>
        }
        .into_any();
    }

    view! {
        <div class="wishlist-feedback-details" class:is-open=move || feedback_open.get()>
            <button
                class="wishlist-feedback-toggle"
                class:is-compact=compact
                type="button"
                aria-label=move || {
                    if compact {
                        tr!("wishlist-feedback-edit")
                    } else {
                        tr!("wishlist-feedback-summary", {"count" => item.get().feedback.len().to_string()})
                    }
                }
                title=move || if compact { tr!("wishlist-feedback-edit") } else { String::new() }
                aria-expanded=move || feedback_open.get().to_string()
                on:click=move |_| feedback_open.update(|open| *open = !*open)
                data-testid="wishliste-feedback-edit"
            >
                {if compact {
                    view! {
                        <svg
                            aria-hidden="true"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path d="M12 20h9"/>
                            <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z"/>
                        </svg>
                    }
                    .into_any()
                } else {
                    view! {
                        {move || tr!("wishlist-feedback-summary", {"count" => item.get().feedback.len().to_string()})}
                    }
                    .into_any()
                }}
            </button>
            <Show when=move || feedback_open.get()>
                <PopupModal data_testid="wishlist-feedback-popup">
                    <button
                        class="wishlist-edit-backdrop"
                        type="button"
                        aria-label=move || tr!("wishlist-feedback-close")
                        on:click=move |_| close_feedback.run(())
                        disabled=move || pending.get()
                    ></button>
                    <div
                        class="wishlist-feedback-content popup-modal-panel"
                        role="dialog"
                        aria-modal="true"
                        aria-label=move || tr!("wishlist-feedback-label")
                        on:keydown=move |event: leptos::ev::KeyboardEvent| {
                            if event.key() == "Escape" {
                                close_feedback.run(());
                            }
                        }
                    >
                        <WishlistReviewList
                            item
                            member_id
                            member_name=member_name.get_value()
                            is_medley
                            selected
                            pending
                            error
                            on_select=save_feedback
                        />
                    </div>
                </PopupModal>
            </Show>
        </div>
    }
    .into_any()
}

#[component]
fn WishlistReviewList(
    item: RwSignal<WishlistItem>,
    member_id: uuid::Uuid,
    member_name: String,
    is_medley: bool,
    selected: RwSignal<Option<WishlistCategory>>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_select: Callback<String>,
) -> impl IntoView {
    let own_name = member_name.clone();
    view! {
        <ul class="wishlist-review-list" data-testid="wishlist-review-list">
            <For
                each=move || {
                    item.get()
                        .feedback
                        .into_iter()
                        .filter(|feedback| feedback.member_id != member_id)
                        .collect::<Vec<_>>()
                }
                key=|feedback| feedback.member_id
                children=move |feedback| {
                    let initial = member_initial(&feedback.member_name);
                    let label = category_label(feedback.category);
                    view! {
                        <li class="wishlist-review-item" data-testid="wishlist-review-item">
                            <span class="wishlist-review-avatar" aria-hidden="true">{initial}</span>
                            <span class="wishlist-review-member">{feedback.member_name}</span>
                            <span class="wishlist-review-status">{label}</span>
                        </li>
                    }
                }
            />
            <li class="wishlist-review-item is-own" data-testid="wishlist-review-item">
                <span class="wishlist-review-avatar" aria-hidden="true">{member_initial(&own_name)}</span>
                <span class="wishlist-review-member">{own_name.clone()}</span>
                <OptionPicker
                    options=Signal::derive(move || {
                        feedback_options(is_medley, selected.get().is_some())
                    })
                    selected_id=Signal::derive(move || {
                        selected.get().map(|category| category.to_string()).unwrap_or_default()
                    })
                    disabled=Signal::derive(move || pending.get())
                    on_select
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
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
    }
}
