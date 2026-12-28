use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn SpecialWishForm(
    title: RwSignal<String>,
    artist: RwSignal<String>,
    link: RwSignal<String>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    submit_label: Signal<String>,
    on_submit: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let form_ref = NodeRef::<leptos::html::Form>::new();
    Effect::new(move |_| {
        if let Some(form) = form_ref.get() {
            crate::components::inline_edit::focus_first_field(&form);
        }
    });

    view! {
        <form
            class="plan-special-form"
            data-testid="plan-special-form"
            node_ref=form_ref
            on:submit=move |event| {
                event.prevent_default();
                on_submit.run(());
            }
        >
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-song-label")}</span>
                <input
                    class="input"
                    maxlength="120"
                    required
                    data-testid="plan-special-title"
                    prop:value=move || title.get()
                    on:input=move |event| title.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-artist-label")}</span>
                <input
                    class="input"
                    maxlength="120"
                    data-testid="plan-special-artist"
                    prop:value=move || artist.get()
                    on:input=move |event| artist.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
            </label>
            <label class="field">
                <span class="field-label">{move || tr!("wishlist-link-label")}</span>
                <input
                    class="input"
                    maxlength="2048"
                    data-testid="plan-special-link"
                    prop:value=move || link.get()
                    on:input=move |event| link.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
            </label>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <div class="form-actions">
                <button
                    class="btn btn-primary btn-sm"
                    type="submit"
                    disabled=move || pending.get() || title.get().trim().is_empty()
                    data-testid="plan-special-save"
                >
                    {move || submit_label.get()}
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    disabled=move || pending.get()
                    on:click=move |_| on_cancel.run(())
                    data-testid="plan-special-cancel"
                >
                    {move || tr!("admin-cancel")}
                </button>
            </div>
        </form>
    }
}
