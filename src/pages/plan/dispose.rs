use super::api::plan_dispose_song;
use crate::pages::wishlist::detail_chrome::ConfirmDeleteDialog;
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
        <ConfirmDeleteDialog
            popup_test_id="plan-song-leave-confirmation"
            dialog_test_id="plan-song-leave-dialog"
            title=Signal::derive(move || tr!("plan-song-leave-title").to_string())
            message=Signal::derive(move || tr!("plan-song-leave-confirm", {"name" => name.get()}))
            confirm_label=Signal::derive(move || tr!("plan-song-leave-delete").to_string())
            confirm_test_id="plan-song-leave-delete"
            cancel_test_id="plan-song-leave-cancel"
            pending=pending.into()
            error=error.into()
            on_confirm=on_delete
            on_cancel=on_cancel
            extra_label=Signal::derive(move || tr!("wishlist-move-to-program").to_string())
            extra_test_id="plan-song-leave-program"
            on_extra=on_program
        />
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
