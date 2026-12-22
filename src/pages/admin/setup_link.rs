use leptos::prelude::*;
use leptos_fluent::tr;
use uuid::Uuid;

#[server(AdminCreateSetupLink, "/api")]
async fn admin_create_setup_link(member_id: Uuid) -> Result<String, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let admin = crate::auth::session::require_admin().await?;
    let token = crate::auth::login::issue_setup_link(&pool, admin.id, member_id)
        .await
        .map_err(crate::auth::auth_error)?;
    Ok(format!("/setup/{token}"))
}

#[component]
pub fn SetupLinkButton(
    member_id: Uuid,
    pending: RwSignal<bool>,
    active: RwSignal<bool>,
    is_current_member: bool,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let url = RwSignal::new(String::new());
    let copied = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let confirming = RwSignal::new(false);

    let create_link = move |_| {
        pending.set(true);
        error.set(None);
        copied.set(false);
        leptos::task::spawn_local(async move {
            match admin_create_setup_link(member_id).await {
                Ok(path) => {
                    url.set(absolute_url(&path));
                    confirming.set(false);
                }
                Err(message) => {
                    error.set(Some(message.to_string()));
                    confirming.set(false);
                }
            }
            pending.set(false);
        });
    };

    view! {
        <button
            class="btn btn-ghost btn-sm"
            type="button"
            data-testid="admin-setup-link"
            on:click=move |_| {
                url.set(String::new());
                error.set(None);
                copied.set(false);
                confirming.set(true);
                open.set(true);
            }
            disabled=move || pending.get() || !active.get() || is_current_member
        >
            {move || tr!("admin-setup-link")}
        </button>
        <Show when=move || open.get()>
            <div class="admin-delete-backdrop">
                <section
                    class="admin-delete-dialog"
                    role="dialog"
                    aria-modal="true"
                    aria-label=move || tr!("admin-setup-link")
                    on:keydown=move |event: leptos::ev::KeyboardEvent| {
                        if event.key() == "Escape" {
                            open.set(false);
                        }
                    }
                >
                    <div class="admin-delete-dialog-content">
                        <h2>{move || tr!("admin-setup-link")}</h2>
                        {move || {
                            if let Some(message) = error.get() {
                                view! {
                                    <p class="form-error" data-testid="admin-setup-error" role="alert">{message}</p>
                                }.into_any()
                            } else if confirming.get() {
                                view! {
                                    <p>{tr!("admin-setup-link-hint")}</p>
                                }.into_any()
                            } else if !url.get().is_empty() {
                                view! {
                                    <p>{tr!("admin-setup-link-ready")}</p>
                                    <input
                                        class="input"
                                        data-testid="admin-setup-url"
                                        type="text"
                                        readonly
                                        prop:value=url.get()
                                    />
                                }.into_any()
                            } else {
                                ().into_any()
                            }
                        }}
                        <div class="admin-delete-dialog-actions">
                            {move || {
                                if confirming.get() && error.get().is_none() {
                                    view! {
                                        <button
                                            class="btn btn-primary btn-sm"
                                            type="button"
                                            data-testid="admin-setup-confirm"
                                            on:click=create_link
                                            disabled=move || pending.get()
                                        >
                                            {tr!("admin-setup-link-confirm")}
                                        </button>
                                    }.into_any()
                                } else if !url.get().is_empty() {
                                    view! {
                                        <button
                                            class="btn btn-primary btn-sm"
                                            type="button"
                                            data-testid="admin-setup-copy"
                                            on:click=move |_| copy_setup_url(&url.get_untracked(), copied)
                                        >
                                            {if copied.get() {
                                                tr!("admin-setup-link-copied")
                                            } else {
                                                tr!("admin-setup-link-copy")
                                            }}
                                        </button>
                                    }.into_any()
                                } else {
                                    ().into_any()
                                }
                            }}
                            <button
                                class="btn btn-ghost btn-sm"
                                type="button"
                                data-testid="admin-setup-close"
                                on:click=move |_| open.set(false)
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

fn absolute_url(path: &str) -> String {
    #[cfg(feature = "hydrate")]
    if let Some(window) = web_sys::window()
        && let Ok(origin) = window.location().origin()
    {
        return format!("{origin}{path}");
    }
    path.to_string()
}

fn copy_setup_url(url: &str, copied: RwSignal<bool>) {
    copied.set(true);
    #[cfg(feature = "hydrate")]
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().clipboard().write_text(url);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = url;
}
