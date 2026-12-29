use super::api::plan_dispose_item;
use super::catalog::entry_title;
use crate::{
    components::confirm_dialog::ConfirmDeleteDialog,
    models::{PlanEntry, ProgramEntryRef, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;

/// Leave dialog for a plan-only song, used by the board and the detail page.
#[component]
pub(crate) fn PlanOnlySongDelete(
    item_id: uuid::Uuid,
    open: RwSignal<bool>,
    name: Signal<String>,
    on_cancel: Callback<()>,
    on_done: Callback<()>,
) -> impl IntoView {
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    view! {
        <ConfirmDeleteDialog
            open
            pending
            title=Signal::derive(move || tr!("plan-song-leave-title").to_string())
            message=Signal::derive(move || tr!("plan-song-leave-confirm", {"name" => name.get()}))
            confirm_label=Signal::derive(move || tr!("plan-song-leave-delete").to_string())
            confirm_test_id="plan-song-leave-delete"
            cancel_test_id="plan-song-leave-cancel"
            error=Signal::derive(move || error.get())
            on_confirm=Callback::new(move |_| {
                dispose_item(item_id, true, pending, error, move || on_done.run(()));
            })
            extra_label=Signal::derive(move || tr!("wishlist-move-to-program").to_string())
            extra_test_id="plan-song-leave-program"
            on_extra=Callback::new(move |_| {
                dispose_item(item_id, false, pending, error, move || on_done.run(()));
            })
            on_cancel
            popup_test_id="plan-song-leave-confirmation"
            dialog_test_id="plan-song-leave-dialog"
        />
    }
}

#[component]
pub(super) fn PlanLeaveHost(
    leaving: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    reload: Callback<()>,
) -> impl IntoView {
    let song = Memo::new(move |_| {
        let entry_id = leaving.get()?;
        let entry = entries
            .get()
            .into_iter()
            .find(|entry| entry.id == entry_id)?;
        let ProgramEntryRef::Song(song_id) = entry.kind else {
            return None;
        };
        Some((song_id, entry_title(&entry, &catalog.get())))
    });
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        if leaving.get().is_some() {
            open.set(true);
        }
    });
    view! {
        <Show when=move || song.get().is_some()>
            <PlanOnlySongDelete
                item_id=song.get().map(|(song_id, _)| song_id).unwrap_or_default()
                open
                name=Signal::derive(move || {
                    song.get().map(|(_, title)| title).unwrap_or_default()
                })
                on_cancel=Callback::new(move |_| leaving.set(None))
                on_done=Callback::new(move |_| {
                    leaving.set(None);
                    reload.run(());
                })
            />
        </Show>
    }
}

fn dispose_item(
    item_id: uuid::Uuid,
    delete_song: bool,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_done: impl Fn() + 'static,
) {
    if pending.get_untracked() {
        return;
    }
    pending.set(true);
    error.set(None);
    leptos::task::spawn_local(async move {
        match plan_dispose_item(item_id, delete_song).await {
            Ok(()) => on_done(),
            Err(message) => error.set(Some(message.to_string())),
        }
        pending.set(false);
    });
}
