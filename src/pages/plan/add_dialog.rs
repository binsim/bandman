use super::api::{plan_add_entry, plan_add_special};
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
    reload: Callback<()>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let creating_special = RwSignal::new(false);
    let title = RwSignal::new(String::new());
    let artist = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let form_error = RwSignal::new(Option::<String>::None);
    let search_ref = NodeRef::<leptos::html::Input>::new();

    Effect::new(move |_| {
        if section.get().is_some()
            && !creating_special.get()
            && let Some(input) = search_ref.get()
        {
            focus_search(&input);
        }
    });

    let close = Callback::new(move |_: ()| {
        section.set(None);
        query.set(String::new());
        creating_special.set(false);
        title.set(String::new());
        artist.set(String::new());
        link.set(String::new());
        pending.set(false);
        form_error.set(None);
    });

    let candidates = Memo::new(move |_| {
        let planned: Vec<_> = entries.get().into_iter().map(|entry| entry.kind).collect();
        let needle = query.get().trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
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
            let candidate = PlanAddCandidate::from_item(reference, &item, &catalog.get());
            if !candidate.matches(&needle) {
                continue;
            }
            options.push(candidate);
        }
        options
    });

    let add_catalog = move |reference: ProgramEntryRef| {
        let Some(target) = section.get_untracked() else {
            return;
        };
        pending.set(true);
        form_error.set(None);
        leptos::task::spawn_local(async move {
            match plan_add_entry(reference, target).await {
                Ok(_) => {
                    if section.get_untracked() == Some(target) {
                        close.run(());
                        reload.run(());
                    }
                }
                Err(error) => {
                    if section.get_untracked() == Some(target) {
                        form_error.set(Some(error.to_string()));
                    }
                }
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
            panel_class="plan-add-dialog"
        >
            <Show
                when=move || creating_special.get()
                fallback=move || view! {
                    <label class="field">
                        <span class="field-label">{move || tr!("plan-add-search")}</span>
                        <input
                            class="input"
                            type="search"
                            autocomplete="off"
                            data-testid="plan-add-search"
                            node_ref=search_ref
                            prop:value=move || query.get()
                            on:input=move |event| {
                                query.set(event_target_value(&event));
                                form_error.set(None);
                            }
                        />
                    </label>
                    <Show when=move || form_error.get().is_some()>
                        <p class="form-error" role="alert">{move || form_error.get().unwrap_or_default()}</p>
                    </Show>
                    <div class="plan-add-options">
                        <Show when=move || query.get().trim().is_empty()>
                            <p class="muted" data-testid="plan-add-hint">
                                {move || tr!("plan-add-search-hint")}
                            </p>
                        </Show>
                        <Show when=move || {
                            !query.get().trim().is_empty() && candidates.get().is_empty()
                        }>
                            <p class="muted" data-testid="plan-add-empty">
                                {move || tr!("plan-add-empty")}
                            </p>
                        </Show>
                        <For
                            each=move || candidates.get()
                            key=|candidate| candidate.reference
                            children=move |candidate| {
                                let reference = candidate.reference;
                                let detail = candidate.detail.clone();
                                let show_detail = detail.clone();
                                view! {
                                    <button
                                        class="plan-add-candidate"
                                        type="button"
                                        disabled=move || pending.get()
                                        data-testid="plan-add-candidate"
                                        on:click=move |_| add_catalog(reference)
                                    >
                                        <span class="plan-add-candidate-title">{candidate.title.clone()}</span>
                                        <Show when=move || show_detail.is_some()>
                                            <span class="plan-add-candidate-detail">{detail.clone()}</span>
                                        </Show>
                                    </button>
                                }
                            }
                        />
                    </div>
                    <Show when=move || !query.get().trim().is_empty()>
                        <div class="plan-add-special">
                            <button
                                class="plan-add-candidate"
                                type="button"
                                disabled=move || pending.get()
                                data-testid="plan-add-special"
                                on:click=move |_| {
                                    title.set(query.get_untracked().trim().to_string());
                                    artist.set(String::new());
                                    link.set(String::new());
                                    form_error.set(None);
                                    creating_special.set(true);
                                }
                            >
                                <span class="plan-add-candidate-title">
                                    {move || {
                                        tr!("plan-special-add-query", { "name" => query.get() })
                                    }}
                                </span>
                            </button>
                        </div>
                    </Show>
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
                        let Some(target) = section.get_untracked() else {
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
                                target,
                            ).await {
                                Ok(_) => {
                                    if section.get_untracked() == Some(target) {
                                        close.run(());
                                        reload.run(());
                                    }
                                }
                                Err(error) => {
                                    if section.get_untracked() == Some(target) {
                                        form_error.set(Some(error.to_string()));
                                    }
                                }
                            }
                            pending.set(false);
                        });
                    })
                    on_cancel=Callback::new(move |_| {
                        creating_special.set(false);
                        artist.set(String::new());
                        link.set(String::new());
                        form_error.set(None);
                    })
                />
            </Show>
        </WishlistAddDialog>
    }
}

#[derive(Clone, PartialEq)]
struct PlanAddCandidate {
    reference: ProgramEntryRef,
    title: String,
    detail: Option<String>,
    search_text: String,
}

impl PlanAddCandidate {
    fn from_item(
        reference: ProgramEntryRef,
        item: &WishlistItem,
        catalog: &[WishlistItem],
    ) -> Self {
        match reference {
            ProgramEntryRef::Song(_) => {
                let detail = item
                    .artist
                    .as_deref()
                    .map(str::trim)
                    .filter(|artist| !artist.is_empty())
                    .map(str::to_string);
                let search_text =
                    format!("{} {}", item.title, detail.as_deref().unwrap_or_default())
                        .to_lowercase();
                Self {
                    reference,
                    title: item.title.clone(),
                    detail,
                    search_text,
                }
            }
            ProgramEntryRef::Medley(medley_id) => {
                let title = item.medley_name.clone().unwrap_or_default();
                let count = item.medley_size.unwrap_or(0);
                let song_titles = catalog
                    .iter()
                    .filter(|song| song.medley_id == Some(medley_id))
                    .map(|song| song.title.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                Self {
                    reference,
                    search_text: format!("{title} {song_titles}").to_lowercase(),
                    title,
                    detail: Some(
                        tr!("wishlist-medley-song-count", { "count" => count }).to_string(),
                    ),
                }
            }
        }
    }

    fn matches(&self, needle: &str) -> bool {
        self.search_text.contains(needle)
    }
}

#[cfg(feature = "hydrate")]
fn focus_search(input: &web_sys::HtmlInputElement) {
    let _ = input.focus();
}

#[cfg(not(feature = "hydrate"))]
fn focus_search<T>(_input: &T) {}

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
