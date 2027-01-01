use super::chrome::{
    CategoryPanel, LabelsPanel, MedleyCategoryField, MedleyLabelsField, MoveToProgramButton,
    find_category,
};
use super::description::RevisionHistory;
use super::discussion::{DiscussionPanel, render_comment};
use super::feedback::FeedbackControl;
use super::files::FilesPanel;
use super::heading::IssueHeading;
use super::medley_editor::MedleySongsEditor;
use super::page::{detail_back_label, detail_query, detail_return};
use super::song_information::MedleySongInfo;
use super::song_picker::MedleySongPicker;
use crate::pages::wishlist::api::{
    wishlist_create_medley, wishlist_description_revisions, wishlist_disband_medley,
    wishlist_medley_transitions, wishlist_rename_medley,
};
use crate::{
    components::{
        dismissible::listen_dismiss, icons::EditIconButton, inline_edit::focus_first_field,
    },
    models::{MedleyTransition, Member, MemberRole, SongMetadataOptions, WishlistItem},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_query_map};

pub(super) fn medley_songs(items: &[WishlistItem], medley_id: uuid::Uuid) -> Vec<WishlistItem> {
    let mut songs: Vec<_> = items
        .iter()
        .filter(|item| item.medley_id == Some(medley_id))
        .cloned()
        .collect();
    songs.sort_by_key(|item| item.medley_position);
    songs
}

#[component]
pub(super) fn MedleyCreate(items: RwSignal<Vec<WishlistItem>>, member: Member) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let song_id = use_query_map().with_untracked(|query| {
        query
            .get("song")
            .as_deref()
            .and_then(|id| uuid::Uuid::parse_str(id).ok())
    });
    let draft_name = RwSignal::new(String::new());
    let selected_ids = RwSignal::new(song_id.into_iter().collect::<Vec<_>>());
    let category = RwSignal::new(song_id.and_then(|song_id| {
        items
            .get_untracked()
            .into_iter()
            .find(|item| item.id == song_id)
            .and_then(|item| item.song_category)
    }));
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let label_ids = RwSignal::new(Vec::<uuid::Uuid>::new());
    let draft_description = RwSignal::new(String::new());
    let draft_transitions = RwSignal::new(Vec::<(uuid::Uuid, String)>::new());
    Effect::new(move |_| {
        let ids = selected_ids.get();
        draft_transitions.update(|rows| {
            let next = ids
                .iter()
                .map(|id| {
                    let body = rows
                        .iter()
                        .find(|(song_id, _)| song_id == id)
                        .map(|(_, body)| body.clone())
                        .unwrap_or_default();
                    (*id, body)
                })
                .collect::<Vec<_>>();
            if *rows != next {
                *rows = next;
            }
        });
    });
    let duplicate_name =
        Memo::new(move |_| medley_name_taken(&items.get(), &draft_name.get(), None));
    let navigate = use_navigate();
    let (back_href, back_from) = detail_return();
    let query = detail_query();
    let name_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(form) = name_ref.get() {
            focus_first_field(&form);
        }
    });
    let create_medley = Callback::new({
        let navigate = navigate.clone();
        move |_: ()| {
            if pending.get()
                || duplicate_name.get()
                || draft_name.get().trim().is_empty()
                || selected_ids.get().len() < 2
            {
                return;
            }
            pending.set(true);
            error.set(None);
            let ids = selected_ids.get();
            let name = draft_name.get();
            let category_id = category.get().map(|category| category.id);
            let labels = label_ids.get();
            let description = draft_description.get();
            let transitions = draft_transitions
                .get()
                .into_iter()
                .map(|(_, body)| body)
                .collect::<Vec<_>>();
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match wishlist_create_medley(
                    ids,
                    name,
                    category_id,
                    Some(labels),
                    description,
                    transitions,
                )
                .await
                {
                    Ok(medley_id) => {
                        navigate(&format!("/medley/{medley_id}{query}"), Default::default());
                    }
                    Err(message) => error.set(Some(medley_error_message(message))),
                }
                pending.set(false);
            });
        }
    });
    let on_select = Callback::new(move |category_id: String| {
        category.set(find_category(
            &options.get_untracked(),
            uuid::Uuid::parse_str(&category_id).ok(),
        ));
    });
    view! {
        <div class="medley-create" data-testid="wishlist-medley-create">
            <a class="detail-back" href=back_href data-testid="wishlist-detail-back">{move || detail_back_label(back_from)}</a>
            <header class="detail-heading">
                <div class="detail-state-line">
                    <span class="detail-state" data-testid="wishlist-issue-open">
                        <span aria-hidden="true"></span>
                        {move || tr!("wishlist-medley-start")}
                    </span>
                    <span>{tr!("wishlist-medley-created-by", {"name" => member.name.clone()})}</span>
                </div>
                <div class="title-edit medley-name-edit" node_ref=name_ref>
                    <input
                        class="input"
                        data-testid="medley-name-input"
                        maxlength="120"
                        required
                        aria-label=move || tr!("wishlist-medley-name")
                        placeholder=move || tr!("wishlist-medley-name")
                        prop:value=move || draft_name.get()
                        on:input=move |event| draft_name.set(event_target_value(&event))
                        disabled=move || pending.get()
                    />
                </div>
                <Show when=move || draft_name.get().trim().is_empty()>
                    <p class="form-error" role="alert" data-testid="wishlist-medley-create-error">{move || tr!("wishlist-medley-name-required")}</p>
                </Show>
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
                <Show when=move || duplicate_name.get()>
                    <p class="form-error" role="status">{move || tr!("wishlist-duplicate-medley")}</p>
                </Show>
            </header>
            <div
                class="detail-layout medley-detail"
                data-testid="wishlist-medley-create-layout"
            >
                <div class="detail-main">
                    <div data-testid="wishlist-medley-create-form">
                        <MedleySongPicker
                            items
                            selected_ids
                            pending
                            category_id=Signal::derive(move || category.get().map(|category| category.id))
                            description=draft_description
                            transitions=draft_transitions
                        />
                        <div class="form-actions">
                            <button
                                class="btn btn-primary"
                                type="button"
                                data-testid="save-medley"
                                disabled=move || {
                                    pending.get()
                                        || duplicate_name.get()
                                        || draft_name.get().trim().is_empty()
                                        || selected_ids.get().len() < 2
                                }
                                on:click=move |_| create_medley.run(())
                            >
                                {move || if pending.get() { tr!("wishlist-medley-saving") } else { tr!("wishlist-medley-create") }}
                            </button>
                        </div>
                    </div>
                </div>
                <aside class="detail-sidebar">
                    <CategoryPanel
                        category=Signal::derive(move || category.get())
                        pending
                        on_select
                    />
                    <LabelsPanel
                        selected_ids=label_ids
                        pending
                        on_change=Callback::new(|_| {})
                    />
                </aside>
            </div>
        </div>
    }
}

#[component]
pub(super) fn ExistingMedleyDetail(
    id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    member: Member,
    in_program: bool,
) -> impl IntoView {
    let songs = Memo::new(move |_| medley_songs(&items.get(), id));
    let medley_name = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_name.clone())
            .unwrap_or_default()
    });
    let created_by = Memo::new(move |_| {
        songs
            .get()
            .first()
            .and_then(|item| item.medley_created_by.clone())
    });
    let can_edit = member.role == MemberRole::Admin
        || songs
            .get_untracked()
            .first()
            .and_then(|item| item.medley_created_by_id)
            == Some(member.id);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let editing_name = RwSignal::new(false);
    let editing_songs = RwSignal::new(false);
    let confirm_disband = RwSignal::new(false);
    let navigate = use_navigate();
    let (back_href, back_from) = detail_return();
    let member_store = StoredValue::new(member.clone());
    let discussion_member = member.clone();
    let label_ids = RwSignal::new(
        medley_songs(&items.get_untracked(), id)
            .first()
            .map(|item| {
                item.medley_labels
                    .iter()
                    .map(|label| label.id)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
    );
    let status = Signal::derive(move || {
        songs
            .get()
            .first()
            .map(|item| item.status)
            .unwrap_or_default()
    });
    let reload_transitions = RwSignal::new(0u32);
    let reload_history = RwSignal::new(0u32);
    let history_open = RwSignal::new(false);
    let was_editing_songs = RwSignal::new(false);
    Effect::new(move |_| {
        let editing = editing_songs.get();
        if was_editing_songs.get_untracked() && !editing {
            reload_transitions.update(|value| *value += 1);
            reload_history.update(|value| *value += 1);
        }
        was_editing_songs.set(editing);
    });
    let revisions = Resource::new(
        move || reload_history.get(),
        move |_| async move { wishlist_description_revisions(None, Some(id)).await },
    );
    let transitions = Resource::new(
        move || {
            (
                reload_transitions.get(),
                songs
                    .get()
                    .iter()
                    .map(|item| (item.id, item.medley_position))
                    .collect::<Vec<_>>(),
            )
        },
        move |_| async move { wishlist_medley_transitions(id).await },
    );
    let on_status = Callback::new(move |status| {
        items.update(|items| {
            for item in items.iter_mut().filter(|item| item.medley_id == Some(id)) {
                item.status = status;
            }
        });
    });
    let disband = Callback::new({
        let navigate = navigate.clone();
        move |_: ()| {
            if pending.get() {
                return;
            }
            pending.set(true);
            error.set(None);
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match wishlist_disband_medley(id).await {
                    Ok(()) => navigate(back_href, Default::default()),
                    Err(message) => error.set(Some(message.to_string())),
                }
                pending.set(false);
            });
        }
    });

    view! {
        <a class="detail-back" href=back_href data-testid="wishlist-detail-back">{move || detail_back_label(back_from)}</a>
        <Show when=move || error.get().is_some()>
            <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
        <IssueHeading
            status
            in_program
            plan_only=false
            on_plan=Signal::derive(move || songs.get().first().is_some_and(|item| item.on_plan))
            can_change=can_edit && !in_program
            item_id=None
            medley_id=Some(id)
            on_status=Some(on_status)
            byline=Signal::derive(move || {
                created_by
                    .get()
                    .map(|name| tr!("wishlist-medley-created-by", {"name" => name}).to_string())
            })
            editing=editing_name
        >
            <MedleyTitleEditor
                medley_id=id
                items
                name=medley_name
                editing=editing_name
                pending
            />
        </IssueHeading>
        <div class="detail-layout medley-detail" data-testid="wishlist-medley-detail">
            <div class="detail-main">
                <Show
                    when=move || editing_songs.get()
                    fallback=move || view! {
                        <section class="detail-comment medley-songs-panel" data-testid="wishlist-medley">
                            <header class="detail-comment-header">
                                <strong>{move || tr!("wishlist-medley-songs-title")}</strong>
                                <div class="medley-songs-header-actions">
                                    <Suspense fallback=|| ()>
                                        {move || {
                                            let edited = revisions
                                                .get()
                                                .and_then(Result::ok)
                                                .is_some_and(|rows| !rows.is_empty());
                                            view! {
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
                                            }
                                        }}
                                    </Suspense>
                                    <Show when=move || !in_program>
                                        <EditIconButton
                                            label=Signal::derive(move || tr!("wishlist-medley-edit"))
                                            test_id="medley-edit-button"
                                            disabled=pending.into()
                                            on_click=Callback::new(move |_| editing_songs.set(true))
                                        />
                                    </Show>
                                </div>
                            </header>
                            <Suspense fallback=|| ()>
                                {move || {
                                    let rows = revisions.get().and_then(Result::ok).unwrap_or_default();
                                    let history = StoredValue::new(rows);
                                    view! {
                                        <Show when=move || history_open.get() && !history.get_value().is_empty()>
                                            <RevisionHistory revisions=history.get_value() plain=true/>
                                        </Show>
                                    }
                                }}
                            </Suspense>
                            <div class="detail-comment-body">
                                <Show when=move || {
                                    songs
                                        .get()
                                        .first()
                                        .is_some_and(|item| !item.medley_description.is_empty())
                                }>
                                    <div class="medley-list-description">
                                        <span class="medley-list-description-label">
                                            {move || tr!("wishlist-description-title")}
                                        </span>
                                        <div
                                            class="comment-body"
                                            data-testid="wishlist-description"
                                            inner_html=move || {
                                                render_comment(
                                                    &songs
                                                        .get()
                                                        .first()
                                                        .map(|item| item.medley_description.clone())
                                                        .unwrap_or_default(),
                                                    &[],
                                                )
                                            }
                                        ></div>
                                    </div>
                                </Show>
                                <Suspense fallback=|| ()>
                                    <ol class="medley-songs">
                                        <For
                                            each=move || songs.get()
                                            key=|item| (item.id, item.medley_position)
                                            children=move |item| {
                                                let next_id = songs.get().into_iter().find(|song| {
                                                    song.medley_position
                                                        == item.medley_position.map(|position| position + 1)
                                                }).map(|song| song.id);
                                                view! {
                                                    <MedleySongEntry
                                                        item=item.clone()
                                                        items
                                                        current_member=member_store.get_value()
                                                        in_program
                                                    />
                                                    <MedleyTransitionNote
                                                        from_item_id=item.id
                                                        to_item_id=next_id
                                                        transitions
                                                    />
                                                }
                                            }
                                        />
                                    </ol>
                                </Suspense>
                            </div>
                        </section>
                    }
                >
                    <MedleySongsEditor
                        medley_id=id
                        items
                        songs
                        pending
                        editing=editing_songs
                        can_edit_flow=can_edit && !in_program
                    />
                </Show>
                <DiscussionPanel
                    item_id=None
                    medley_id=Some(id)
                    member=discussion_member.clone()
                    items
                    status
                    in_program
                    plan_only=false
                    can_change=Signal::derive(move || can_edit)
                    on_status
                />
            </div>
            <aside class="detail-sidebar">
                <Show when=move || !in_program>
                    <MedleyCategoryField items medley_id=id pending/>
                </Show>
                <MedleyLabelsField items medley_id=id selected_ids=label_ids pending/>
                <FilesPanel
                    item_id=None
                    medley_id=Some(id)
                    member_id=member_store.get_value().id
                    is_admin=member_store.get_value().role == MemberRole::Admin
                    status
                    in_program
                    plan_only=false
                    on_status
                />
                <Show when=move || !in_program>
                    <MoveToProgramButton
                        name=Signal::derive(move || medley_name.get())
                        is_medley=true
                        id
                    />
                </Show>
                <Show when=move || can_edit && !in_program>
                    <section class="detail-sidebar-section delete-panel">
                        <button
                            class="btn btn-ghost btn-danger btn-sm delete-button"
                            type="button"
                            data-testid="medley-delete-button"
                            on:click=move |_| confirm_disband.set(true)
                            disabled=move || pending.get()
                        >
                            {move || tr!("wishlist-medley-disband")}
                        </button>
                    </section>
                </Show>
            </aside>
        </div>
        <crate::components::confirm_dialog::ConfirmDeleteDialog
            open=confirm_disband
            pending
            title=Signal::derive(move || tr!("wishlist-medley-disband-title").to_string())
            message=Signal::derive(move || {
                tr!("wishlist-medley-disband-confirm", {"name" => medley_name.get()}).to_string()
            })
            confirm_label=Signal::derive(move || tr!("wishlist-medley-disband").to_string())
            error=Signal::derive(move || error.get())
            on_confirm=disband
            popup_test_id="medley-delete-confirmation"
            dialog_test_id="medley-delete-confirmation-dialog"
            confirm_test_id="medley-confirm-delete-button"
            cancel_test_id="medley-cancel-delete-button"
        />
    }
}

#[component]
fn MedleyTitleEditor(
    medley_id: uuid::Uuid,
    items: RwSignal<Vec<WishlistItem>>,
    name: Memo<String>,
    editing: RwSignal<bool>,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let draft = RwSignal::new(name.get_untracked());
    let error = RwSignal::new(Option::<String>::None);
    let form_ref = NodeRef::<leptos::html::Form>::new();
    let reset = move || {
        draft.set(name.get_untracked());
        error.set(None);
        editing.set(false);
    };
    let save = Callback::new(move |_: ()| {
        if pending.get() || !editing.get() || draft.get().trim().is_empty() {
            return;
        }
        let new_name = draft.get().trim().to_string();
        if new_name == name.get_untracked() {
            editing.set(false);
            return;
        }
        if medley_name_taken(&items.get_untracked(), &new_name, Some(medley_id)) {
            error.set(Some(tr!("wishlist-duplicate-medley")));
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_rename_medley(medley_id, new_name.clone()).await {
                Ok(()) => {
                    items.update(|items| {
                        for item in items
                            .iter_mut()
                            .filter(|item| item.medley_id == Some(medley_id))
                        {
                            item.medley_name = Some(new_name.clone());
                        }
                    });
                    editing.set(false);
                }
                Err(message) => error.set(Some(medley_error_message(message))),
            }
            pending.set(false);
        });
    });
    Effect::new(move |_| {
        if editing.get()
            && let Some(form) = form_ref.get()
        {
            focus_first_field(&form);
        }
    });
    listen_dismiss(
        Signal::derive(move || editing.get()),
        form_ref,
        save,
        Callback::new(move |_| reset()),
        None,
        pending.into(),
    );

    view! {
        <Show
            when=move || editing.get()
            fallback=move || view! {
                <div class="detail-title-row">
                    <div class="detail-title">
                        <h1 data-testid="wishlist-open-medley-details">{move || name.get()}</h1>
                    </div>
                    <EditIconButton
                        label=Signal::derive(move || tr!("wishlist-edit-medley-details"))
                        test_id="wishlist-detail-edit"
                        on_click=Callback::new(move |_| {
                            reset();
                            editing.set(true);
                        })
                    />
                </div>
            }
        >
            <form
                class="title-edit medley-name-edit"
                data-testid="wishlist-medley-edit-form"
                node_ref=form_ref
                on:submit=move |event| {
                    event.prevent_default();
                    save.run(());
                }
                on:keydown=move |event: leptos::ev::KeyboardEvent| {
                    if event.key() == "Escape" && !pending.get() {
                        event.prevent_default();
                        reset();
                    } else if event.key() == "Enter" && !pending.get() {
                        event.prevent_default();
                        save.run(());
                    }
                }
            >
                <input
                    class="input"
                    data-testid="medley-name-edit"
                    maxlength="120"
                    required
                    aria-label=move || tr!("wishlist-medley-name")
                    prop:value=move || draft.get()
                    on:input=move |event| draft.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
                <Show when=move || error.get().is_some()>
                    <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
                </Show>
            </form>
        </Show>
    }
}

#[component]
fn MedleySongEntry(
    item: WishlistItem,
    items: RwSignal<Vec<WishlistItem>>,
    current_member: Member,
    in_program: bool,
) -> impl IntoView {
    let song_id = item.id;
    let song = RwSignal::new(item);
    Effect::new(move |_| {
        if let Some(updated) = items.get().into_iter().find(|entry| entry.id == song_id) {
            song.set(updated);
        }
    });
    view! {
        <li
            class="medley-detail-song"
            data-song-name=move || song.get().title
        >
            <div class="medley-detail-song-heading">
                <span class="medley-song-number">
                    {move || song.get().medley_position.unwrap_or_default() + 1}
                </span>
                <div class="medley-song-title">
                    <div class="medley-song-title-text">
                        <h3>{move || song.get().title}</h3>
                        <span class="medley-song-title-meta">
                            <Show when=move || song.get().artist.is_some()>
                                <span class="artist" data-testid="wishlist-medley-song-artist">
                                    {move || song.get().artist}
                                </span>
                            </Show>
                        </span>
                    </div>
                </div>
            </div>
            <MedleySongInfo item=song/>
            <Show when=move || !in_program>
                <FeedbackControl
                    item=song
                    items
                    current_member=current_member.clone()
                    expandable=true
                />
            </Show>
        </li>
    }
}

#[component]
fn MedleyTransitionNote(
    from_item_id: uuid::Uuid,
    to_item_id: Option<uuid::Uuid>,
    transitions: Resource<Result<Vec<MedleyTransition>, ServerFnError>>,
) -> impl IntoView {
    let body = Signal::derive(move || {
        transitions
            .get()
            .and_then(Result::ok)
            .unwrap_or_default()
            .into_iter()
            .find(|transition| {
                transition.from_item_id == from_item_id && transition.to_item_id == to_item_id
            })
            .map(|transition| transition.body)
            .unwrap_or_default()
    });
    let html = Signal::derive(move || render_comment(&body.get(), &[]));

    view! {
        <Show when=move || !body.get().is_empty()>
            <li
                class="medley-transition"
                data-testid="wishlist-medley-transition"
                data-from=from_item_id.to_string()
                data-to=to_item_id.map(|id| id.to_string()).unwrap_or_default()
            >
                <div class="medley-transition-body">
                    <div class="comment-body" inner_html=move || html.get()></div>
                </div>
            </li>
        </Show>
    }
}

pub(super) fn medley_error_message(message: impl ToString) -> String {
    let message = message.to_string();
    if message.contains("A medley with this name already exists") {
        tr!("wishlist-duplicate-medley")
    } else {
        message
    }
}

pub(super) fn medley_name_taken(
    items: &[WishlistItem],
    name: &str,
    except_id: Option<uuid::Uuid>,
) -> bool {
    let name = name.trim();
    items.iter().any(|item| {
        item.medley_id != except_id
            && item
                .medley_name
                .as_deref()
                .is_some_and(|existing| existing.trim().eq_ignore_ascii_case(name))
    })
}
