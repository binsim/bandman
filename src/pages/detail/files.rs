use super::discussion_api::{wishlist_delete_page_file, wishlist_page_files};
use crate::components::icons::TrashIcon;
use crate::models::WishlistStatus;
use leptos::prelude::*;
use leptos_fluent::tr;

#[component]
pub(super) fn FilesPanel(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    member_id: uuid::Uuid,
    is_admin: bool,
    #[prop(optional)] status: Option<Signal<WishlistStatus>>,
    #[prop(optional)] in_program: bool,
    #[prop(optional)] plan_only: bool,
    #[prop(optional)] on_status: Option<Callback<WishlistStatus>>,
) -> impl IntoView {
    let reload = RwSignal::new(0u32);
    let files = Resource::new(
        move || reload.get(),
        move |_| async move { wishlist_page_files(item_id, medley_id).await },
    );
    let pending = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let file_input = NodeRef::<leptos::html::Input>::new();

    view! {
        <section class="wishlist-issue-sidebar-section wishlist-files-panel" data-testid="wishlist-files-panel">
            <header>
                <h2>{move || tr!("wishlist-files-title")}</h2>
                <label class="btn btn-ghost btn-sm" data-testid="wishlist-files-attach">
                    {move || tr!("wishlist-discussion-attach")}
                    <input
                        class="sr-only"
                        type="file"
                        multiple
                        accept=".pdf,.doc,.docx,application/pdf,application/msword,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                        node_ref=file_input
                        data-testid="wishlist-files-input"
                        disabled=move || pending.get()
                        on:change=move |_| {
                            pending.set(true);
                            error.set(None);
                            leptos::task::spawn_local(async move {
                                match upload_files(item_id, medley_id, file_input).await {
                                    Ok(()) => {
                                        if !in_program
                                            && !plan_only
                                            && status.is_some_and(|value| {
                                                value.get_untracked() == WishlistStatus::Open
                                            })
                                            && let Some(on_status) = on_status
                                        {
                                            on_status.run(WishlistStatus::InProgress);
                                        }
                                        reload.update(|value| *value += 1);
                                    }
                                    Err(message) => error.set(Some(message)),
                                }
                                clear_file_input(file_input);
                                pending.set(false);
                            });
                        }
                    />
                </label>
            </header>
            <Suspense fallback=|| view! { <p class="muted">{move || tr!("wishlist-loading")}</p> }>
                {move || match files.get() {
                    Some(Ok(files)) if files.is_empty() => view! {
                        <p class="muted">{move || tr!("wishlist-files-empty")}</p>
                    }.into_any(),
                    Some(Ok(files)) => view! {
                        <ul class="wishlist-files-list">
                            {files.into_iter().map(|file| {
                                let href = format!("/api/files/{}", file.id);
                                let can_delete = is_admin || file.uploaded_by == Some(member_id);
                                let file_id = file.id;
                                view! {
                                    <li>
                                        <a href=href data-testid="wishlist-files-item">{file.file_name}</a>
                                        <Show when=move || can_delete>
                                            <button
                                                class="wishlist-icon-button is-danger"
                                                type="button"
                                                aria-label=move || tr!("wishlist-delete")
                                                title=move || tr!("wishlist-delete")
                                                data-testid="wishlist-files-delete"
                                                disabled=move || pending.get()
                                                on:click=move |_| {
                                                    pending.set(true);
                                                    error.set(None);
                                                    leptos::task::spawn_local(async move {
                                                        match wishlist_delete_page_file(file_id).await {
                                                            Ok(()) => reload.update(|value| *value += 1),
                                                            Err(message) => error.set(Some(message.to_string())),
                                                        }
                                                        pending.set(false);
                                                    });
                                                }
                                            >
                                                <TrashIcon/>
                                            </button>
                                        </Show>
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                    }.into_any(),
                    Some(Err(message)) => view! {
                        <p class="form-error" role="alert">{message.to_string()}</p>
                    }.into_any(),
                    None => ().into_any(),
                }}
            </Suspense>
            <Show when=move || error.get().is_some()>
                <p class="form-error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

async fn upload_files(
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
    file_input: NodeRef<leptos::html::Input>,
) -> Result<(), String> {
    #[cfg(feature = "hydrate")]
    {
        let Some(files) = file_input.get().and_then(|input| input.files()) else {
            return Ok(());
        };
        if files.length() == 0 {
            return Ok(());
        }
        let form = web_sys::FormData::new().map_err(|_| "Request failed".to_string())?;
        if let Some(item_id) = item_id {
            form.append_with_str("item_id", &item_id.to_string())
                .map_err(|_| "Request failed".to_string())?;
        }
        if let Some(medley_id) = medley_id {
            form.append_with_str("medley_id", &medley_id.to_string())
                .map_err(|_| "Request failed".to_string())?;
        }
        for index in 0..files.length() {
            if let Some(file) = files.get(index) {
                if file.size() as usize > crate::models::MAX_ATTACHMENT_BYTES {
                    return Err("Each file must be 10 MB or smaller".into());
                }
                form.append_with_blob_and_filename("file", &file, &file.name())
                    .map_err(|_| "Request failed".to_string())?;
            }
        }
        crate::pages::form_post::send_form_request("POST", "/api/files", Some(form))
            .await
            .map(|_| ())
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (item_id, medley_id, file_input);
        Ok(())
    }
}

fn clear_file_input(file_input: NodeRef<leptos::html::Input>) {
    #[cfg(feature = "hydrate")]
    if let Some(input) = file_input.get() {
        input.set_value("");
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = file_input;
}
