use super::chrome::member_avatar;
use super::discussion::{TimelineTime, mark_open_started, render_comment};
use crate::components::icons::EditIconButton;
use crate::models::{DescriptionRevision, WishlistStatus};
use crate::pages::wishlist::api::{wishlist_description_revisions, wishlist_update_description};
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
    let history_open = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let reload = RwSignal::new(0u32);
    let html = Signal::derive(move || render_comment(&description.get(), &[]));
    let revisions = Resource::new(
        move || reload.get(),
        move |_| async move { wishlist_description_revisions(item_id, medley_id).await },
    );
    let start_edit = move |_| {
        draft.set(description.get_untracked());
        error.set(None);
        history_open.set(false);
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
                    reload.update(|value| *value += 1);
                }
                Err(message) => error.set(Some(message.to_string())),
            }
            pending.set(false);
        });
    };
    let show_body = move || editing.get() || !description.get().is_empty();

    view! {
        <Suspense fallback=|| ()>
            {move || {
                let revisions = revisions.get().and_then(Result::ok).unwrap_or_default();
                let edited = !revisions.is_empty();
                let history = StoredValue::new(revisions);
                view! {
                    <Show when=move || can_edit || editing.get() || !description.get().is_empty() || edited>
                        <section
                            class="detail-comment description-panel"
                            class:is-empty=move || !show_body()
                            data-testid="wishlist-description-panel"
                        >
                            <header class="detail-comment-header">
                                <strong>{move || tr!("wishlist-description-title")}</strong>
                                <Show when=move || edited>
                                    <button
                                        class="description-edited"
                                        type="button"
                                        data-testid="wishlist-description-edited"
                                        aria-expanded=move || history_open.get().to_string()
                                        on:click=move |_| history_open.update(|open| *open = !*open)
                                    >
                                        {move || tr!("wishlist-description-edited")}
                                    </button>
                                </Show>
                                <Show when=move || can_edit && !editing.get()>
                                    <EditIconButton
                                        label=Signal::derive(move || tr!("wishlist-description-edit"))
                                        test_id="wishlist-description-edit"
                                        disabled=pending.into()
                                        on_click=Callback::new(start_edit)
                                    />
                                </Show>
                            </header>
                            <Show when=move || history_open.get() && edited>
                                <div
                                    class="description-history"
                                    data-testid="wishlist-description-history"
                                >
                                    {move || {
                                        history
                                            .get_value()
                                            .into_iter()
                                            .map(revision_view)
                                            .collect_view()
                                    }}
                                </div>
                            </Show>
                            <Show when=show_body>
                                <div class="detail-comment-body">
                                    <Show
                                        when=move || editing.get()
                                        fallback=move || view! {
                                            <div class="comment-body" data-testid="wishlist-description" inner_html=move || html.get()></div>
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
            }}
        </Suspense>
    }
}

fn revision_view(revision: DescriptionRevision) -> impl IntoView {
    let html = render_comment(&revision.body, &[]);
    view! {
        <article class="description-revision">
            {member_avatar(revision.actor_name.clone())}
            <div>
                <header>
                    <strong>{revision.actor_name}</strong>
                    <TimelineTime created_at=revision.created_at plain=true/>
                </header>
                <div class="comment-body" inner_html=html></div>
            </div>
        </article>
    }
}
