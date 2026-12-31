use super::discussion::mark_open_started;
use crate::components::icons::EditIconButton;
use crate::models::WishlistStatus;
use crate::pages::wishlist::api::wishlist_update_description;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn DescriptionPanel(
    description: Signal<String>,
    can_edit: bool,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    status: Signal<WishlistStatus>,
    in_program: bool,
    plan_only: bool,
    on_status: Callback<WishlistStatus>,
    on_saved: Callback<String>,
) -> impl IntoView {
    let editing = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let html =
        Signal::derive(move || super::comment_markdown::render_comment(&description.get(), &[]));
    let start_edit = move |_| {
        draft.set(description.get_untracked());
        error.set(None);
        editing.set(true);
    };
    let save = move |_| {
        if pending.get() {
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_update_description(item_id, medley_id, draft.get()).await {
                Ok(saved) => {
                    on_saved.run(saved);
                    mark_open_started(status, in_program, plan_only, on_status);
                    editing.set(false);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };

    let show_panel = move || can_edit || editing.get() || !description.get().is_empty();
    let show_body = move || editing.get() || !description.get().is_empty();
    view! {
        <Show when=show_panel>
            <section
                class="wishlist-issue-comment wishlist-description-panel"
                class:is-empty=move || !show_body()
                data-testid="wishlist-description-panel"
            >
                <header class="wishlist-issue-comment-header">
                    <strong>{move || tr!("wishlist-description-title")}</strong>
                    <Show when=move || can_edit && !editing.get()>
                        <EditIconButton
                            label=Signal::derive(move || tr!("wishlist-description-edit"))
                            test_id="wishlist-description-edit"
                            disabled=pending.into()
                            on_click=Callback::new(start_edit)
                        />
                    </Show>
                </header>
                <Show when=show_body>
                    <div class="wishlist-issue-comment-body">
                        <Show
                            when=move || editing.get()
                            fallback=move || view! {
                                <div class="wishlist-comment-body" data-testid="wishlist-description" inner_html=move || html.get()></div>
                            }
                        >
                            <textarea
                                class="input"
                                rows="3"
                                prop:value=move || draft.get()
                                on:input=move |event| draft.set(event_target_value(&event))
                                disabled=move || pending.get()
                                data-testid="wishlist-description-input"
                            />
                            <div class="form-actions">
                                <button
                                    class="btn btn-primary btn-sm"
                                    type="button"
                                    data-testid="wishlist-description-save"
                                    disabled=move || pending.get()
                                    on:click=save
                                >
                                    {move || tr!("wishlist-comment-save")}
                                </button>
                                <button
                                    class="btn btn-ghost btn-sm"
                                    type="button"
                                    disabled=move || pending.get()
                                    on:click=move |_| editing.set(false)
                                >
                                    {move || tr!("admin-cancel")}
                                </button>
                            </div>
                        </Show>
                        <Show when=move || error.get().is_some()>
                            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                        </Show>
                    </div>
                </Show>
            </section>
        </Show>
    }
}
