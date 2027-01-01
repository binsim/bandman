use super::chrome::{
    CategoryPanel, LabelsPanel, MoveToProgramButton, SongCategoryField, SongLabelsField,
    find_category,
};
use super::description::DescriptionPanel;
use super::discussion::DiscussionPanel;
use super::feedback::FeedbackControl;
use super::files::FilesPanel;
use super::heading::IssueHeading;
use super::page::{detail_back_label, detail_query, detail_return};
use super::song_information::{SongInformationPanel, SongTitleEditor};
use crate::components::{confirm_dialog::ConfirmDeleteDialog, inline_edit::focus_first_field};
use crate::models::{Member, MemberRole, SongMetadataOptions, WishlistItem, WishlistStatus};
use crate::pages::plan::PlanOnlySongDelete;
use crate::pages::wishlist::{
    api::{wishlist_create_with_metadata, wishlist_delete},
    song_fields::SongDetailFields,
    song_suggest::{SuggestField, SuggestKind, resume_after_lookup},
};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_query_map};

#[component]
pub(super) fn SongCreate(items: RwSignal<Vec<WishlistItem>>, member: Member) -> impl IntoView {
    let options = expect_context::<RwSignal<SongMetadataOptions>>();
    let category_id = use_query_map().with_untracked(|query| {
        query
            .get("category")
            .as_deref()
            .and_then(|id| uuid::Uuid::parse_str(id).ok())
    });
    let title = RwSignal::new(String::new());
    let artist = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let tempo = RwSignal::new(String::new());
    let musical_key = RwSignal::new(String::new());
    let category = RwSignal::new(find_category(&options.get_untracked(), category_id));
    let label_ids = RwSignal::new(Vec::<uuid::Uuid>::new());
    let pending = RwSignal::new(false);
    let lookup_pending = RwSignal::new(false);
    let create_error = RwSignal::new(Option::<String>::None);
    let create_after_lookup = RwSignal::new(false);
    let title_form_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if !title.get().trim().is_empty() {
            create_error.set(None);
        }
    });
    Effect::new(move |_| {
        if let Some(form) = title_form_ref.get() {
            focus_first_field(&form);
        }
    });
    let duplicate = Memo::new(move |_| {
        let title = title.get().trim().to_lowercase();
        if title.is_empty() {
            return None;
        }
        let artist = artist.get().trim().to_lowercase();
        let items = items.get();
        if items.iter().any(|item| {
            item.title.trim().to_lowercase() == title
                && item
                    .artist
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
                    == artist
        }) {
            Some(true)
        } else if items
            .iter()
            .any(|item| item.title.trim().to_lowercase() == title)
        {
            Some(false)
        } else {
            None
        }
    });
    let navigate = use_navigate();
    let (back_href, back_from) = detail_return();
    let query = detail_query();
    let create_song = Callback::new({
        let navigate = navigate.clone();
        move |_: ()| {
            if pending.get() || duplicate.get() == Some(true) {
                return;
            }
            if title.get().trim().is_empty() {
                create_error.set(Some(tr!("wishlist-title-required").to_string()));
                return;
            }
            if lookup_pending.get()
                && (tempo.get().trim().is_empty() || musical_key.get().trim().is_empty())
            {
                create_after_lookup.set(true);
                return;
            }
            pending.set(true);
            create_error.set(None);
            let title_value = title.get().trim().to_string();
            let artist_value = artist.get().trim().to_string();
            let link_value = link.get().trim().to_string();
            let tempo_value = tempo.get();
            let musical_key_value = musical_key.get();
            let category_id = category.get().map(|category| category.id);
            let labels = label_ids.get();
            let navigate = navigate.clone();
            leptos::task::spawn_local(async move {
                match wishlist_create_with_metadata(
                    title_value,
                    artist_value,
                    link_value,
                    tempo_value,
                    musical_key_value,
                    category_id,
                    Some(labels),
                )
                .await
                {
                    Ok(created) => {
                        navigate(&format!("/song/{}{query}", created.id), Default::default());
                    }
                    Err(message) => create_error.set(Some(message.to_string())),
                }
                pending.set(false);
            });
        }
    });
    resume_after_lookup(lookup_pending, create_after_lookup, create_song);
    let on_select = Callback::new(move |category_id: String| {
        category.set(find_category(
            &options.get_untracked(),
            uuid::Uuid::parse_str(&category_id).ok(),
        ));
    });
    view! {
        <div class="song-create" data-testid="wishlist-song-create">
            <a class="detail-back" href=back_href data-testid="wishlist-detail-back">{move || detail_back_label(back_from)}</a>
            <header class="detail-heading">
                <div class="detail-state-line">
                    <span class="detail-state" data-testid="wishlist-issue-open">
                        <span aria-hidden="true"></span>
                        {move || tr!("wishlist-add-title")}
                    </span>
                    <span>{tr!("wishlist-proposed-by", {"name" => member.name.clone()})}</span>
                </div>
                <div class="title-edit" node_ref=title_form_ref>
                    <SuggestField
                        kind=SuggestKind::Title
                        title
                        artist
                        tempo
                        musical_key
                        disabled=pending.into()
                        pending=lookup_pending
                        error=create_error
                        test_id="add-song-name".to_string()
                        with_placeholders=true
                        required=true
                    />
                    <SuggestField
                        kind=SuggestKind::Artist
                        title
                        artist
                        tempo
                        musical_key
                        disabled=pending.into()
                        pending=lookup_pending
                        error=create_error
                        test_id="wishlist-artist".to_string()
                        with_placeholders=true
                    />
                </div>
                <Show when=move || duplicate.get().is_some()>
                    <p class="form-error" role="status" data-testid="wishlist-duplicate-warning">
                        {move || if duplicate.get() == Some(true) {
                            tr!("wishlist-duplicate-exact")
                        } else {
                            tr!("wishlist-duplicate-title")
                        }}
                    </p>
                </Show>
                <Show when=move || create_error.get().is_some()>
                    <p class="form-error" role="alert" data-testid="wishlist-create-error">
                        {move || create_error.get().unwrap_or_default()}
                    </p>
                </Show>
            </header>
            <div class="detail-layout" data-testid="wishlist-song-create-layout">
                <div class="detail-main">
                    <div class="form-actions">
                        <button
                            class="btn btn-primary"
                            type="button"
                            data-testid="create-song"
                            disabled=move || pending.get() || duplicate.get() == Some(true)
                            on:click=move |_| create_song.run(())
                        >
                            {move || if pending.get() {
                                tr!("wishlist-saving")
                            } else {
                                tr!("wishlist-add-button")
                            }}
                        </button>
                    </div>
                </div>
                <aside class="detail-sidebar">
                    <CategoryPanel
                        category=Signal::derive(move || category.get())
                        pending
                        on_select
                    />
                    <section
                        class="detail-sidebar-section song-information-panel"
                        data-testid="wishlist-song-information-panel"
                    >
                        <header>
                            <h2>{move || tr!("wishlist-song-information")}</h2>
                        </header>
                        <div
                            class="song-information-add"
                            data-testid="wishlist-song-information-editor"
                        >
                            <SongDetailFields
                                title
                                artist
                                link
                                tempo
                                musical_key
                                disabled=pending.into()
                                pending=lookup_pending
                                error=create_error
                            />
                        </div>
                    </section>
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
pub(super) fn ExistingSongDetail(
    item: WishlistItem,
    items: RwSignal<Vec<WishlistItem>>,
    member: Member,
) -> impl IntoView {
    let id = item.id;
    let in_program = item.program_position.is_some();
    let plan_only = item.plan_only;
    let item = RwSignal::new(item);
    let label_ids = RwSignal::new(
        item.get_untracked()
            .labels
            .iter()
            .map(|label| label.id)
            .collect::<Vec<_>>(),
    );
    let can_edit = member.role == MemberRole::Admin
        || item.get_untracked().proposed_by_id == Some(member.id)
        || plan_only;
    let editing = RwSignal::new(false);
    let edit_pending = RwSignal::new(false);
    let confirm_delete = RwSignal::new(false);
    let navigate = use_navigate();
    let on_updated = Callback::new(move |updated: WishlistItem| {
        items.update(|items| {
            if let Some(item) = items.iter_mut().find(|item| item.id == updated.id) {
                *item = updated;
            }
        });
    });
    let (back_href, back_from) = detail_return();
    let query = detail_query();
    let on_deleted = Callback::new({
        let navigate = navigate.clone();
        move |_: ()| navigate(back_href, Default::default())
    });
    let discussion_member = member.clone();
    let reviews_member = member.clone();
    let files_member_id = member.id;
    let files_admin = member.role == MemberRole::Admin;
    let status = Signal::derive(move || item.get().status);
    let on_status = Callback::new(move |status| {
        item.update(|item| item.status = status);
        on_updated.run(item.get_untracked());
    });
    let delete_pending = RwSignal::new(false);
    let delete_error = RwSignal::new(Option::<String>::None);
    let delete_song = Callback::new(move |_| {
        delete_pending.set(true);
        delete_error.set(None);
        leptos::task::spawn_local(async move {
            match wishlist_delete(id).await {
                Ok(()) => {
                    on_deleted.run(());
                    confirm_delete.set(false);
                }
                Err(message) => delete_error.set(Some(message.to_string())),
            }
            delete_pending.set(false);
        });
    });
    let create_medley_href = if query.is_empty() {
        format!("/medley/new?song={id}")
    } else {
        format!("/medley/new?song={id}&{}", query.trim_start_matches('?'))
    };

    view! {
        <a class="detail-back" href=back_href data-testid="wishlist-detail-back">{move || detail_back_label(back_from)}</a>
        <IssueHeading
            status
            in_program
            plan_only=plan_only
            on_plan=Signal::derive(move || item.get().on_plan || item.get().plan_only)
            can_change=can_edit && item.get_untracked().medley_id.is_none() && !in_program
            item_id=Some(id)
            medley_id=None
            on_status=Some(on_status)
            byline=Signal::derive(move || {
                Some(tr!("wishlist-proposed-by", {"name" => item.get().proposed_by}).to_string())
            })
            editing
        >
            <SongTitleEditor item can_edit editing pending=edit_pending on_updated/>
        </IssueHeading>
        <div class="detail-layout" data-testid="wishlist-song-detail">
            <div class="detail-main">
                <DescriptionPanel
                    description=Signal::derive(move || item.get().description)
                    can_edit=can_edit && !in_program
                    item_id=Some(id)
                    medley_id=None
                    status
                    in_program
                    plan_only=plan_only
                    on_status
                    on_saved=Callback::new(move |description| {
                        item.update(|item| item.description = description);
                        on_updated.run(item.get_untracked());
                    })
                />
                <DiscussionPanel
                    item_id=Some(id)
                    medley_id=None
                    member=discussion_member.clone()
                    items
                    status
                    in_program
                    plan_only=plan_only
                    can_change=Signal::derive(move || {
                        can_edit && item.get().medley_id.is_none() && !item.get().plan_only
                    })
                    on_status
                />
                <Show when=move || {
                    item.get().medley_id.is_none()
                        && !in_program
                        && !item.get().plan_only
                        && item.get().status != WishlistStatus::Rejected
                }>
                    <section class="create-medley-from-song">
                        <a
                            class="btn btn-ghost btn-sm"
                            href=create_medley_href.clone()
                            data-testid="wishlist-create-medley-from-song"
                        >
                            {move || tr!("wishlist-create-medley-from-song")}
                        </a>
                    </section>
                </Show>
            </div>
            <aside class="detail-sidebar">
                <Show when=move || !in_program>
                    <SongCategoryField item pending=edit_pending on_updated/>
                </Show>
                <SongInformationPanel
                    item
                    can_edit
                    pending=edit_pending
                    on_updated
                />
                <Show when=move || !in_program>
                    <section class="detail-sidebar-section" data-testid="wishlist-reviews-panel">
                        <header>
                            <h2>{move || tr!("wishlist-reviews-title")}</h2>
                        </header>
                        <FeedbackControl item items current_member=reviews_member.clone()/>
                    </section>
                </Show>
                <SongLabelsField item selected_ids=label_ids pending=edit_pending on_updated/>
                <FilesPanel
                    item_id=Some(id)
                    medley_id=None
                    member_id=files_member_id
                    is_admin=files_admin
                    status
                    in_program
                    plan_only=plan_only
                    on_status
                />
                <Show when=move || {
                    item.get().medley_id.is_none() && !in_program && !item.get().plan_only
                }>
                    <MoveToProgramButton
                        name=Signal::derive(move || item.get().title)
                        is_medley=false
                        id
                    />
                </Show>
                <Show when=move || can_edit>
                    <section class="detail-sidebar-section delete-panel">
                        <button
                            class="btn btn-ghost btn-danger btn-sm delete-button"
                            type="button"
                            data-testid="wishlist-delete"
                            on:click=move |_| confirm_delete.set(true)
                        >
                            {move || tr!("wishlist-delete")}
                        </button>
                    </section>
                </Show>
            </aside>
        </div>
        {move || {
            if item.get().plan_only {
                view! {
                    <PlanOnlySongDelete
                        item_id=id
                        open=confirm_delete
                        name=Signal::derive(move || item.get().title)
                        on_cancel=Callback::new(move |_| confirm_delete.set(false))
                        on_done=on_deleted
                    />
                }
                .into_any()
            } else {
                view! {
                    <ConfirmDeleteDialog
                        open=confirm_delete
                        pending=delete_pending
                        title=Signal::derive(move || tr!("wishlist-delete-title").to_string())
                        message=Signal::derive(move || {
                            tr!("wishlist-confirm-delete", {"name" => item.get().title}).to_string()
                        })
                        confirm_label=Signal::derive(move || {
                            if delete_pending.get() {
                                tr!("wishlist-deleting").to_string()
                            } else {
                                tr!("wishlist-delete").to_string()
                            }
                        })
                        error=Signal::derive(move || delete_error.get())
                        on_confirm=delete_song
                        popup_test_id="edit-song-form"
                        dialog_test_id="delete-confirmation-popup"
                        confirm_test_id="wishlist-confirm-delete"
                        cancel_test_id="wishlist-cancel-delete"
                    />
                }
                .into_any()
            }
        }}
    }
}
