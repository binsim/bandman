mod create_member;
mod setup_link;
mod song_metadata;

use crate::{
    models::{Member, MemberRole},
    pages::admin::create_member::CreateMemberForm,
    pages::admin::setup_link::SetupLinkButton,
};
use leptos::prelude::*;
use leptos_fluent::tr;
use song_metadata::SongMetadataAdmin;
use uuid::Uuid;

type MemberFeedback = Option<(Uuid, String)>;

#[server(AdminListMembers, "/api")]
pub(super) async fn admin_list_members() -> Result<Vec<Member>, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_admin().await?;
    Member::list_all(&pool)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[server(AdminUpdateMemberDetails, "/api")]
pub(super) async fn admin_update_member_details(
    member_id: Uuid,
    name: String,
    role: MemberRole,
    active: bool,
) -> Result<Member, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    crate::auth::session::require_admin().await?;
    let mut member = Member::find_by_id(&pool, member_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))?
        .ok_or_else(|| ServerFnError::new("Member not found"))?;
    member
        .update_details(&pool, &name, role, active)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))?;
    Ok(member)
}
#[server(AdminDeleteMember, "/api")]
pub(super) async fn admin_delete_member(member_id: Uuid) -> Result<(), ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let admin = crate::auth::session::require_admin().await?;
    if admin.id == member_id {
        return Err(ServerFnError::new("You cannot delete your own account"));
    }
    Member::delete(&pool, member_id)
        .await
        .map_err(|error| ServerFnError::new(error.to_string()))
}

#[component]
pub fn AdminPage() -> impl IntoView {
    let current_member = expect_context::<Resource<Option<Member>>>();
    let members = Resource::new(|| (), |_| async move { admin_list_members().await });

    view! {
        <Suspense fallback=|| view! {
            <p class="muted">{move || tr!("admin-loading")}</p>
        }>
            {move || match current_member.get().flatten() {
                Some(member) if member.role == MemberRole::Admin => view! {
                    <div class="admin-page">
                    <header class="admin-page-header">
                        <p class="eyebrow">{move || tr!("admin-eyebrow")}</p>
                        <h1>{move || tr!("admin-title")}</h1>
                        <p class="lead">{move || tr!("admin-lead")}</p>
                    </header>
                    {match members.get() {
                        Some(Ok(members)) => view! {
                            <AdminMembersLoaded members current_member=member />
                        }.into_any(),
                        Some(Err(error)) => view! {
                            <section>
                                <h1>{tr!("admin-title")}</h1>
                                <p class="form-error">{error.to_string()}</p>
                            </section>
                        }.into_any(),
                        None => ().into_any(),
                    }}
                    </div>
                }.into_any(),
                _ => view! {
                    <section>
                        <h1>{tr!("admin-title")}</h1>
                        <p class="form-error" data-testid="admin-access-denied">{tr!("admin-access-denied-title")}</p>
                        <a class="btn btn-primary" href=move || crate::auth::login_href("/admin")>{move || tr!("nav-login")}</a>
                    </section>
                }.into_any()
            }}
        </Suspense>
    }
}

#[component]
fn AdminMembersLoaded(members: Vec<Member>, current_member: Member) -> impl IntoView {
    let members = RwSignal::new(members);
    let feedback = RwSignal::new(MemberFeedback::None);
    let active_panel = RwSignal::new(AdminSettingsPanel::Members);
    let active_metadata_subsection = RwSignal::new(AdminMetadataSubsection::Categories);
    let metadata_subsections_expanded = RwSignal::new(false);
    let on_member_created = Callback::new(move |member: Member| {
        members.update(|members| {
            members.push(member);
            sort_members(members);
        });
    });
    let on_member_updated = Callback::new(move |member: Member| {
        members.update(|members| {
            if let Some(existing) = members.iter_mut().find(|existing| existing.id == member.id) {
                *existing = member.clone();
                sort_members(members);
            }
        });
    });
    let on_member_deleted = Callback::new(move |member_id| {
        members.update(|members| members.retain(|member| member.id != member_id));
    });

    view! {
        <div class="admin-settings-layout">
            <nav
                class="admin-settings-nav"
                aria-label=move || tr!("admin-settings-nav-label")
                data-testid="admin-settings-navigation"
            >
                <button
                    class=move || if active_panel.get() == AdminSettingsPanel::Members {
                        "admin-settings-nav-link is-active"
                    } else {
                        "admin-settings-nav-link"
                    }
                    type="button"
                    data-testid="admin-settings-nav-members"
                    on:click=move |_| active_panel.set(AdminSettingsPanel::Members)
                >
                    {move || tr!("admin-members-title")}
                </button>
                <div class="admin-settings-nav-group">
                    <div class="admin-settings-nav-group-header">
                        <button
                            class=move || if active_panel.get() == AdminSettingsPanel::SongMetadata {
                                "admin-settings-nav-link is-active"
                            } else {
                                "admin-settings-nav-link"
                            }
                            type="button"
                            data-testid="admin-settings-nav-metadata"
                            on:click=move |_| active_panel.set(AdminSettingsPanel::SongMetadata)
                        >
                            {move || tr!("admin-song-metadata-title")}
                        </button>
                        <button
                            class="admin-settings-nav-toggle"
                            type="button"
                            aria-controls="admin-song-metadata-subnav"
                            aria-expanded=move || metadata_subsections_expanded.get().to_string()
                            aria-label=move || if metadata_subsections_expanded.get() {
                                tr!("admin-settings-collapse-metadata")
                            } else {
                                tr!("admin-settings-expand-metadata")
                            }
                            data-testid="admin-settings-toggle-metadata"
                            on:click=move |_| metadata_subsections_expanded.update(|expanded| *expanded = !*expanded)
                        >
                            <span class="sr-only">
                                {move || if metadata_subsections_expanded.get() {
                                    tr!("admin-settings-collapse-metadata")
                                } else {
                                    tr!("admin-settings-expand-metadata")
                                }}
                            </span>
                        </button>
                    </div>
                    <div
                        class="admin-settings-nav-subitems"
                        id="admin-song-metadata-subnav"
                        data-testid="admin-settings-metadata-subitems"
                        hidden=move || !metadata_subsections_expanded.get()
                    >
                        <a
                            class=move || if active_panel.get() == AdminSettingsPanel::SongMetadata && active_metadata_subsection.get() == AdminMetadataSubsection::Categories {
                                "admin-settings-nav-link admin-settings-nav-child is-active"
                            } else {
                                "admin-settings-nav-link admin-settings-nav-child"
                            }
                            href="#admin-song-categories-section"
                            on:click=move |_| {
                                active_panel.set(AdminSettingsPanel::SongMetadata);
                                active_metadata_subsection.set(AdminMetadataSubsection::Categories);
                            }
                        >
                            {move || tr!("admin-song-categories-title")}
                        </a>
                        <a
                            class=move || if active_panel.get() == AdminSettingsPanel::SongMetadata && active_metadata_subsection.get() == AdminMetadataSubsection::Labels {
                                "admin-settings-nav-link admin-settings-nav-child is-active"
                            } else {
                                "admin-settings-nav-link admin-settings-nav-child"
                            }
                            href="#admin-song-labels-section"
                            on:click=move |_| {
                                active_panel.set(AdminSettingsPanel::SongMetadata);
                                active_metadata_subsection.set(AdminMetadataSubsection::Labels);
                            }
                        >
                            {move || tr!("admin-song-labels-title")}
                        </a>
                    </div>
                </div>
            </nav>
            <div class="admin-settings-content">
                <div hidden=move || active_panel.get() != AdminSettingsPanel::Members>
                    <MembersTable
                        members
                        current_member
                        on_member_created=on_member_created
                        on_member_updated=on_member_updated
                        on_member_deleted
                        feedback
                    />
                </div>
                <div hidden=move || active_panel.get() != AdminSettingsPanel::SongMetadata>
                    <SongMetadataAdmin />
                </div>
            </div>
        </div>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AdminSettingsPanel {
    Members,
    SongMetadata,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AdminMetadataSubsection {
    Categories,
    Labels,
}

fn sort_members(members: &mut [Member]) {
    members.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
}

#[component]
fn MembersTable(
    members: RwSignal<Vec<Member>>,
    current_member: Member,
    on_member_created: Callback<Member>,
    on_member_updated: Callback<Member>,
    on_member_deleted: Callback<Uuid>,
    feedback: RwSignal<MemberFeedback>,
) -> impl IntoView {
    view! {
        <section
            class="card admin-settings-section"
            id="admin-members-section"
            data-testid="admin-members-section"
        >
            <header class="admin-settings-section-header">
                <div>
                    <h2>{move || tr!("admin-members-title")}</h2>
                    <p>{move || tr!("admin-members-description")}</p>
                </div>
                <span class="admin-section-count">{move || members.get().len()}</span>
            </header>
            <div class="admin-members-content">
                <CreateMemberForm on_created=on_member_created />
                <div class="admin-table-wrap">
                    <table class="admin-table">
                        <thead>
                            <tr>
                                <th>{move || tr!("admin-column-name")}</th>
                                <th>{move || tr!("admin-column-role")}</th>
                                <th>{move || tr!("admin-column-status")}</th>
                                <th>{move || tr!("admin-column-last-login")}</th>
                                <th><span class="sr-only">{move || tr!("admin-column-actions")}</span></th>
                            </tr>
                        </thead>
                        <tbody>
                            <For
                                each=move || members.get()
                                key=|member| member.id
                                children=move |member| {
                                    let is_current_member = current_member.id == member.id;
                                    view! {
                                        <MemberRow
                                            member
                                            is_current_member
                                            on_change=on_member_updated
                                            on_deleted=on_member_deleted
                                            feedback
                                        />
                                    }
                                }
                            />
                        </tbody>
                    </table>
                </div>
            </div>
        </section>
    }
}

#[component]
fn MemberRow(
    member: Member,
    is_current_member: bool,
    on_change: Callback<Member>,
    on_deleted: Callback<Uuid>,
    feedback: RwSignal<MemberFeedback>,
) -> impl IntoView {
    let role = RwSignal::new(member.role);
    let name_input = RwSignal::new(member.name.clone());
    let original_name = RwSignal::new(member.name.clone());
    let original_role = RwSignal::new(member.role);
    let active = RwSignal::new(member.active);
    let original_active = RwSignal::new(member.active);
    let pending = RwSignal::new(false);
    let confirming_delete = RwSignal::new(false);
    let member_id = member.id;
    let name_dirty = Memo::new(move |_| name_input.get().trim() != original_name.get());
    let role_dirty = Memo::new(move |_| role.get() != original_role.get());
    let active_dirty = Memo::new(move |_| active.get() != original_active.get());
    let dirty = Memo::new(move |_| name_dirty.get() || role_dirty.get() || active_dirty.get());
    let last_login = member
        .last_login
        .map(|time| time.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| tr!("admin-never"));
    let role_label = move || format!("{}: {}", tr!("admin-role-label"), name_input.get());
    let save_details = Callback::new(move |_| {
        let name_value = name_input.get();
        let role_value = role.get();
        let active_value = active.get();
        pending.set(true);
        feedback.set(None);
        leptos::task::spawn_local(async move {
            match admin_update_member_details(member_id, name_value, role_value, active_value).await
            {
                Ok(updated_member) => {
                    name_input.set(updated_member.name.clone());
                    original_name.set(updated_member.name.clone());
                    role.set(updated_member.role);
                    original_role.set(updated_member.role);
                    active.set(updated_member.active);
                    original_active.set(updated_member.active);
                    feedback.set(None);
                    on_change.run(updated_member);
                }
                Err(error) => feedback.set(Some((member_id, error.to_string()))),
            }
            pending.set(false);
        });
    });

    let reset_details = Callback::new(move |_| {
        name_input.set(original_name.get_untracked());
        role.set(original_role.get_untracked());
        active.set(original_active.get_untracked());
        feedback.set(None);
    });

    let delete_member = Callback::new(move |_| {
        pending.set(true);
        feedback.set(None);
        leptos::task::spawn_local(async move {
            match admin_delete_member(member_id).await {
                Ok(()) => {
                    feedback.set(None);
                    on_deleted.run(member_id);
                }
                Err(error) => feedback.set(Some((member_id, error.to_string()))),
            }
            confirming_delete.set(false);
            pending.set(false);
        });
    });

    view! {
        <tr
            data-testid="admin-member-row"
            data-member-id=member_id.to_string()
            data-member-name=move || name_input.get()
        >
            <td data-label=move || tr!("admin-column-name")>
                <div class="admin-role-control">
                    <input
                        class="input"
                        data-testid="admin-member-name-input"
                        type="text"
                        maxlength="80"
                        aria-label=move || tr!("admin-name-label")
                        prop:value=move || name_input.get()
                        on:input=move |event| name_input.set(event_target_value(&event))
                        disabled=move || pending.get()
                    />
                </div>
            </td>
            <td data-label=move || tr!("admin-column-role")>
                <div class="admin-role-control">
                    <select
                        class="select admin-role-select"
                        data-testid="admin-member-role-select"
                        aria-label=role_label
                        prop:value=move || role.get().to_string()
                        on:change=move |event| {
                            match event_target_value(&event).parse::<MemberRole>() {
                                Ok(value) => role.set(value),
                                Err(_) => feedback.set(Some((member_id, tr!("admin-error-role")))),
                            }
                        }
                        disabled=move || pending.get()
                    >
                        <option value=MemberRole::Admin.to_string()>{move || tr!("admin-role-admin")}</option>
                        <option value=MemberRole::Member.to_string()>{move || tr!("admin-role-member")}</option>
                        <option value=MemberRole::Participant.to_string()>{move || tr!("admin-role-participant")}</option>
                    </select>
                </div>
            </td>
            <td data-label=move || tr!("admin-column-status")>
                <button
                    class=move || if active.get() {
                        "status-badge is-active"
                    } else {
                        "status-badge"
                    }
                    type="button"
                    data-testid="admin-toggle-active"
                    aria-label=move || if active.get() {
                        tr!("admin-deactivate")
                    } else {
                        tr!("admin-reactivate")
                    }
                    on:click=move |_| {
                        active.update(|value| *value = !*value);
                        feedback.set(None);
                    }
                    disabled=move || pending.get()
                >
                    {move || if active.get() { tr!("admin-active") } else { tr!("admin-inactive") }}
                </button>
            </td>
            <td data-label=move || tr!("admin-column-last-login")>{last_login}</td>
            <td class="admin-actions">
                <MemberRowActions
                    member_id
                    member_name=name_input
                    is_current_member
                    pending
                    active
                    dirty
                    confirming_delete
                    on_save=save_details
                    on_reset=reset_details
                    on_delete=delete_member
                />
                <MemberRowError member_id feedback />
            </td>
        </tr>
    }
}

#[component]
fn MemberRowActions(
    member_id: Uuid,
    member_name: RwSignal<String>,
    is_current_member: bool,
    pending: RwSignal<bool>,
    active: RwSignal<bool>,
    dirty: Memo<bool>,
    confirming_delete: RwSignal<bool>,
    on_save: Callback<()>,
    on_reset: Callback<()>,
    on_delete: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="admin-role-control">
            <button
                class="btn btn-ghost btn-sm"
                type="button"
                data-testid="admin-save-member"
                on:click=move |_| on_save.run(())
                disabled=move || pending.get() || !dirty.get()
            >
                {move || tr!("admin-save-changes")}
            </button>
            <button
                class="btn btn-ghost btn-sm"
                type="button"
                data-testid="admin-reset-member"
                on:click=move |_| on_reset.run(())
                disabled=move || pending.get() || !dirty.get()
            >
                {move || tr!("admin-reset")}
            </button>
            <SetupLinkButton member_id pending active is_current_member />
            {if is_current_member {
                ().into_any()
            } else {
                view! {
                    <button
                        class="btn btn-ghost btn-danger btn-sm"
                        type="button"
                        data-testid="admin-delete-member"
                        on:click=move |_| confirming_delete.set(true)
                        disabled=move || pending.get() || confirming_delete.get()
                    >
                        {move || tr!("admin-delete")}
                    </button>
                }
                .into_any()
            }}
        </div>
        <AdminDeleteDialog
            confirming_delete
            pending
            title=Signal::derive(move || tr!("admin-delete-title"))
            message=Signal::derive(move || tr!("admin-confirm-delete", {"name" => member_name.get()}))
            on_delete
            dialog_test_id="admin-member-delete-dialog"
            confirm_test_id="admin-confirm-delete"
            cancel_test_id="admin-cancel-delete"
        />
    }
}

#[component]
pub(super) fn AdminDeleteDialog(
    confirming_delete: RwSignal<bool>,
    pending: RwSignal<bool>,
    title: Signal<String>,
    message: Signal<String>,
    on_delete: Callback<()>,
    dialog_test_id: &'static str,
    confirm_test_id: &'static str,
    cancel_test_id: &'static str,
) -> impl IntoView {
    view! {
        <Show when=move || confirming_delete.get()>
            <div class="admin-delete-backdrop">
                <section
                    class="admin-delete-dialog"
                    data-testid=dialog_test_id
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || title.get()
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" {
                            confirming_delete.set(false);
                        }
                    }
                >
                    <div class="admin-delete-dialog-content">
                        <h2>{move || title.get()}</h2>
                        <p>{move || message.get()}</p>
                        <div class="admin-delete-dialog-actions">
                            <button
                                class="btn btn-ghost btn-danger btn-sm"
                                type="button"
                                data-testid=confirm_test_id
                                on:click=move |_| on_delete.run(())
                                disabled=move || pending.get()
                            >
                                {move || tr!("admin-delete")}
                            </button>
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                data-testid=cancel_test_id
                                on:click=move |_| confirming_delete.set(false)
                                disabled=move || pending.get()
                                autofocus
                            >
                                {move || tr!("admin-cancel")}
                            </button>
                        </div>
                    </div>
                </section>
            </div>
        </Show>
    }
}

#[component]
fn MemberRowError(member_id: Uuid, feedback: RwSignal<MemberFeedback>) -> impl IntoView {
    view! {
        <Show when=move || feedback.get().is_some_and(|(id, _)| id == member_id)>
            <p
                class="form-error admin-row-feedback"
                role="status"
                data-testid="admin-row-error"
            >
                {move || {
                    feedback
                        .get()
                        .filter(|(id, _)| *id == member_id)
                        .map(|(_, text)| text)
                        .unwrap_or_default()
                }}
            </p>
        </Show>
    }
}
