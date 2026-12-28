use super::{
    api::{plan_add_entry, plan_add_special},
    special_form::SpecialWishForm,
};
use crate::{
    models::{PlanEntry, PlanSection, ProgramEntryRef, WishlistItem},
    pages::wishlist::add_dialog::WishlistAddDialog,
};
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn PlanAddDialog(
    section: RwSignal<Option<PlanSection>>,
    entries: RwSignal<Vec<PlanEntry>>,
    catalog: RwSignal<Vec<WishlistItem>>,
    save_error: RwSignal<Option<String>>,
    reload: Callback<()>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let creating_special = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let artist = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let form_error = RwSignal::new(Option::<String>::None);

    let close = Callback::new(move |_: ()| {
        section.set(None);
        query.set(String::new());
        creating_special.set(false);
        title.set(String::new());
        artist.set(String::new());
        link.set(String::new());
        form_error.set(None);
    });

    let candidates = Memo::new(move |_| {
        let planned: Vec<_> = entries.get().into_iter().map(|entry| entry.kind).collect();
        let needle = query.get().trim().to_lowercase();
        let mut seen_medleys = Vec::new();
        let mut options = Vec::new();
        for item in catalog.get() {
            if item.plan_only {
                continue;
            }
            let reference = if let Some(medley_id) = item.medley_id {
                if seen_medleys.contains(&medley_id) {
                    continue;
                }
                seen_medleys.push(medley_id);
                ProgramEntryRef::Medley(medley_id)
            } else {
                ProgramEntryRef::Song(item.id)
            };
            if planned.contains(&reference) {
                continue;
            }
            let label = match reference {
                ProgramEntryRef::Song(_) => item.title.clone(),
                ProgramEntryRef::Medley(_) => item.medley_name.clone().unwrap_or_default(),
            };
            if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                continue;
            }
            options.push((reference, label));
        }
        options
    });

    let add_catalog = move |reference: ProgramEntryRef| {
        let Some(section) = section.get_untracked() else {
            return;
        };
        pending.set(true);
        leptos::task::spawn_local(async move {
            match plan_add_entry(reference, section).await {
                Ok(_) => {
                    close.run(());
                    reload.run(());
                }
                Err(error) => save_error.set(Some(error.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <WishlistAddDialog
            open=Signal::derive(move || section.get().is_some())
            on_close=close
            title=tr!("plan-add-title")
            test_id="plan-add-dialog"
            close_test_id="plan-add-close"
        >
            <Show
                when=move || creating_special.get()
                fallback=move || view! {
                    <label class="field">
                        <span class="field-label">{move || tr!("plan-add-search")}</span>
                        <input
                            class="input"
                            data-testid="plan-add-search"
                            prop:value=move || query.get()
                            on:input=move |event| query.set(event_target_value(&event))
                        />
                    </label>
                    <div class="plan-add-options board-place-options">
                        <For
                            each=move || candidates.get()
                            key=|(reference, _)| *reference
                            children=move |(reference, label)| {
                                view! {
                                    <button
                                        class="btn btn-ghost"
                                        type="button"
                                        disabled=move || pending.get()
                                        data-testid="plan-add-candidate"
                                        on:click=move |_| add_catalog(reference)
                                    >
                                        {label}
                                    </button>
                                }
                            }
                        />
                    </div>
                    <button
                        class="btn btn-ghost"
                        type="button"
                        data-testid="plan-add-special"
                        on:click=move |_| creating_special.set(true)
                    >
                        {move || tr!("plan-special-add")}
                    </button>
                }
            >
                <SpecialWishForm
                    title
                    artist
                    link
                    pending
                    error=form_error
                    submit_label=Signal::derive(move || tr!("plan-special-add").to_string())
                    on_submit=Callback::new(move |_| {
                        let Some(section) = section.get_untracked() else {
                            return;
                        };
                        pending.set(true);
                        form_error.set(None);
                        let title_value = title.get_untracked();
                        let artist_value = artist.get_untracked();
                        let link_value = link.get_untracked();
                        leptos::task::spawn_local(async move {
                            match plan_add_special(
                                title_value,
                                Some(artist_value),
                                Some(link_value),
                                section,
                            ).await {
                                Ok(_) => {
                                    close.run(());
                                    reload.run(());
                                }
                                Err(error) => form_error.set(Some(error.to_string())),
                            }
                            pending.set(false);
                        });
                    })
                    on_cancel=Callback::new(move |_| creating_special.set(false))
                />
            </Show>
        </WishlistAddDialog>
    }
}
