use super::api::plan_dispose_song;
use crate::components::layout::PopupModal;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn PlanSongLeaveDialog(
    name: Signal<String>,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_delete: Callback<()>,
    on_program: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    view! {
        <PopupModal data_testid="plan-song-leave-confirmation">
            <div class="admin-delete-backdrop" data-testid="plan-song-leave-dialog">
                <section
                    class="admin-delete-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("plan-song-leave-title")
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" && !pending.get() {
                            on_cancel.run(());
                        }
                    }
                >
                    <div class="admin-delete-dialog-content">
                        <h2>{move || tr!("plan-song-leave-title")}</h2>
                        <p>{move || tr!("plan-song-leave-confirm", {"name" => name.get()})}</p>
                        <Show when=move || error.get().is_some()>
                            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                        </Show>
                        <div class="admin-delete-dialog-actions">
                            <button
                                class="btn btn-ghost btn-danger btn-sm"
                                type="button"
                                data-testid="plan-song-leave-delete"
                                disabled=move || pending.get()
                                on:click=move |_| on_delete.run(())
                            >
                                {move || tr!("plan-song-leave-delete")}
                            </button>
                            <button
                                class="btn btn-primary btn-sm"
                                type="button"
                                data-testid="plan-song-leave-program"
                                disabled=move || pending.get()
                                on:click=move |_| on_program.run(())
                            >
                                {move || tr!("wishlist-move-to-program")}
                            </button>
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                data-testid="plan-song-leave-cancel"
                                disabled=move || pending.get()
                                on:click=move |_| on_cancel.run(())
                            >
                                {move || tr!("admin-cancel")}
                            </button>
                        </div>
                    </div>
                </section>
            </div>
        </PopupModal>
    }
}

pub(super) fn dispose_song(
    entry_id: uuid::Uuid,
    delete_song: bool,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    reload: Callback<()>,
    on_done: Callback<()>,
) {
    if pending.get_untracked() {
        return;
    }
    pending.set(true);
    error.set(None);
    leptos::task::spawn_local(async move {
        match plan_dispose_song(entry_id, delete_song).await {
            Ok(()) => {
                on_done.run(());
                reload.run(());
            }
            Err(message) => error.set(Some(message.to_string())),
        }
        pending.set(false);
    });
}
