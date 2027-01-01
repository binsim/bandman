use super::discussion::{TimelineTime, mark_open_started, render_comment};
use crate::components::avatar::member_avatar;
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
    let start_edit = Callback::new(move |_: ()| {
        draft.set(description.get_untracked());
        error.set(None);
        history_open.set(false);
        editing.set(true);
    });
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
                            class="description-panel"
                            class:is-empty=move || !show_body()
                            class:is-editing=move || editing.get()
                            aria-label=move || tr!("wishlist-description-title")
                            data-testid="wishlist-description-panel"
                        >
                            <Show when=move || edited || (can_edit && !editing.get())>
                                <div class="description-actions">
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
                                            on_click=start_edit
                                        />
                                    </Show>
                                </div>
                            </Show>
                            <Show when=move || history_open.get() && edited>
                                <RevisionHistory revisions=history.get_value() plain=false/>
                            </Show>
                            <Show when=move || can_edit && !show_body()>
                                <button
                                    class="description-add"
                                    type="button"
                                    data-testid="wishlist-description-add"
                                    on:click=move |_| start_edit.run(())
                                >
                                    {move || tr!("wishlist-description-add")}
                                </button>
                            </Show>
                            <Show when=show_body>
                                <div class="description-body">
                                    <Show
                                        when=move || editing.get()
                                        fallback=move || view! {
                                            <div
                                                class="comment-body"
                                                data-testid="wishlist-description"
                                                inner_html=move || html.get()
                                            ></div>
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

#[component]
pub(super) fn RevisionHistory(revisions: Vec<DescriptionRevision>, plain: bool) -> impl IntoView {
    let open_id = RwSignal::new(revisions.first().map(|revision| revision.id));
    view! {
        <div class="description-history" data-testid="wishlist-description-history">
            {revisions
                .into_iter()
                .map(|revision| revision_view(revision, plain, open_id))
                .collect_view()}
        </div>
    }
}

fn revision_view(
    revision: DescriptionRevision,
    plain: bool,
    open_id: RwSignal<Option<uuid::Uuid>>,
) -> impl IntoView {
    let id = revision.id;
    let html = render_comment(&revision.body, &[]);
    let body = revision.body.clone();
    let open = move || open_id.get() == Some(id);
    view! {
        <article class="description-revision" class:is-open=open>
            {member_avatar(revision.actor_name.clone())}
            <div>
                <button
                    class="description-revision-toggle"
                    type="button"
                    aria-expanded=move || open().to_string()
                    on:click=move |_| open_id.set(Some(id))
                >
                    <strong>{revision.actor_name}</strong>
                    <TimelineTime created_at=revision.created_at plain=true/>
                </button>
                <Show when=open>
                    {if plain {
                        list_snapshot_view(body.clone()).into_any()
                    } else {
                        view! { <div class="comment-body" inner_html=html.clone()></div> }.into_any()
                    }}
                </Show>
            </div>
        </article>
    }
}

fn list_snapshot_view(body: String) -> impl IntoView {
    let mut seen_song = false;
    body.lines()
        .map(|line| {
            if let Some((number, title, artist)) = parse_list_song_line(line) {
                seen_song = true;
                view! {
                    <div class="description-revision-song">
                        <span class="description-revision-number">{number}</span>
                        <strong>{title}</strong>
                        {artist.map(|artist| {
                            view! { <span class="artist">{format!(" – {artist}")}</span> }
                        })}
                    </div>
                }
                .into_any()
            } else if line.is_empty() {
                view! { <div class="description-revision-gap"></div> }.into_any()
            } else if seen_song {
                view! { <div class="description-revision-note">{line.to_string()}</div> }.into_any()
            } else {
                view! { <div class="description-revision-description">{line.to_string()}</div> }
                    .into_any()
            }
        })
        .collect_view()
}

fn parse_list_song_line(line: &str) -> Option<(String, String, Option<String>)> {
    let (number, rest) = line.split_once(". ")?;
    if number.is_empty() || !number.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    match rest.rsplit_once(" – ") {
        Some((title, artist)) if !title.is_empty() && !artist.is_empty() => Some((
            format!("{number}."),
            title.to_string(),
            Some(artist.to_string()),
        )),
        _ => Some((format!("{number}."), rest.to_string(), None)),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_list_song_line;

    #[test]
    fn reads_song_title_and_artist_from_list_history() {
        assert_eq!(
            parse_list_song_line("1. The Reason – Hoobastank"),
            Some((
                "1.".to_string(),
                "The Reason".to_string(),
                Some("Hoobastank".to_string())
            ))
        );
        assert_eq!(
            parse_list_song_line("2. Pour Some Sugar On Me"),
            Some(("2.".to_string(), "Pour Some Sugar On Me".to_string(), None))
        );
        assert_eq!(parse_list_song_line("Direkt ins Riff."), None);
    }
}
