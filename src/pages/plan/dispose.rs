use super::api::plan_dispose_item;
use super::catalog::entry_title;
use crate::{
    models::{PlanEntry, ProgramEntryRef, WishlistItem},
    pages::wishlist::detail_chrome::ConfirmDeleteDialog,
};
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

#[component]
pub(super) fn PlanLeaveHost(
    leaving: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    reload: Callback<()>,
) -> impl IntoView {
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    view! {
        <Show when=move || leaving.get().is_some()>
            <PlanSongLeaveDialog
                name=Signal::derive(move || {
                    let Some(entry_id) = leaving.get() else {
                        return String::new();
                    };
                    entries
                        .get()
                        .into_iter()
                        .find(|entry| entry.id == entry_id)
                        .map(|entry| entry_title(&entry, &catalog.get()))
                        .unwrap_or_default()
                })
                pending
                error
                on_delete=Callback::new(move |_| {
                    dispose_leaving(leaving, entries, true, pending, error, reload);
                })
                on_program=Callback::new(move |_| {
                    dispose_leaving(leaving, entries, false, pending, error, reload);
                })
                on_cancel=Callback::new(move |_| leaving.set(None))
            />
        </Show>
    }
}

/// Leave dialog for a plan-only song opened from its detail page.
#[component]
pub(crate) fn PlanOnlySongDelete(
    item_id: uuid::Uuid,
    name: Signal<String>,
    open: RwSignal<bool>,
    on_done: Callback<()>,
) -> impl IntoView {
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    view! {
        <Show when=move || open.get()>
            <PlanSongLeaveDialog
                name
                pending
                error
                on_delete=Callback::new(move |_| {
                    dispose_item(item_id, true, pending, error, move || {
                        open.set(false);
                        on_done.run(());
                    });
                })
                on_program=Callback::new(move |_| {
                    dispose_item(item_id, false, pending, error, move || {
                        open.set(false);
                        on_done.run(());
                    });
                })
                on_cancel=Callback::new(move |_| open.set(false))
            />
        </Show>
    }
}

fn dispose_leaving(
    leaving: RwSignal<Option<uuid::Uuid>>,
    entries: RwSignal<Vec<PlanEntry>>,
    delete_song: bool,
    pending: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    reload: Callback<()>,
) {
    let Some(entry_id) = leaving.get_untracked() else {
        return;
    };
    let Some(ProgramEntryRef::Song(song_id)) = entries
        .get_untracked()
        .into_iter()
        .find(|entry| entry.id == entry_id)
        .map(|entry| entry.kind)
    else {
        return;
    };
    dispose_item(song_id, delete_song, pending, error, move || {
        leaving.set(None);
        reload.run(());
    });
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
