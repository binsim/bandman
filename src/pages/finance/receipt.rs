use super::detail::localize_finance_error;
use leptos::prelude::*;
use leptos_fluent::tr;
use uuid::Uuid;

#[component]
pub fn ExpenseReceiptPanel(
    expense_id: Uuid,
    initial_name: Option<String>,
    #[prop(optional)] private: bool,
) -> impl IntoView {
    let receipt_name = RwSignal::new(initial_name);
    let receipt_input = NodeRef::<leptos::html::Input>::new();
    let pending = RwSignal::new(false);
    let confirming = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);

    let upload = move |_| {
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match upload_receipt(expense_id, private, receipt_input).await {
                Ok(()) => {
                    if let Some(name) = selected_receipt_name(receipt_input) {
                        receipt_name.set(Some(name));
                    }
                }
                Err(message) => error.set(Some(localize_finance_error(&message))),
            }
            if let Some(input) = receipt_input.get() {
                input.set_value("");
            }
            pending.set(false);
        });
    };

    let remove = Callback::new(move |_| {
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match delete_receipt(expense_id, private).await {
                Ok(()) => {
                    receipt_name.set(None);
                    confirming.set(false);
                }
                Err(message) => error.set(Some(localize_finance_error(&message))),
            }
            pending.set(false);
        });
    });

    view! {
        <section class="wishlist-issue-sidebar-section finance-receipt-panel" data-testid="finance-expense-receipt-panel">
            <header>
                <h2>{move || tr!("finance-receipt")}</h2>
                <label class="btn btn-ghost btn-sm" data-testid="finance-expense-receipt-add">
                    {move || if receipt_name.get().is_some() {
                        tr!("finance-receipt-replace")
                    } else {
                        tr!("finance-receipt-add")
                    }}
                    <input class="sr-only" type="file" accept="application/pdf,.pdf"
                        data-testid="finance-expense-receipt"
                        node_ref=receipt_input
                        disabled=move || pending.get()
                        on:change=upload/>
                </label>
            </header>
            {move || match receipt_name.get() {
                Some(name) => view! {
                    <a href=receipt_href(expense_id, private) target="_blank" rel="noreferrer"
                        data-testid="finance-expense-receipt-link">{name}</a>
                }.into_any(),
                None => view! {
                    <p class="muted">{move || tr!("finance-receipt-empty")}</p>
                }.into_any(),
            }}
            {move || error.get().map(|message| view! {
                <p class="form-error" role="alert">{message}</p>
            })}
            <Show when=move || receipt_name.get().is_some()>
                <button class="btn btn-ghost btn-danger btn-sm" type="button"
                    data-testid="finance-expense-receipt-remove"
                    disabled=move || pending.get()
                    on:click=move |_| {
                        error.set(None);
                        confirming.set(true);
                    }>
                    {move || tr!("finance-receipt-remove")}
                </button>
            </Show>
        </section>
        <crate::components::confirm_dialog::ConfirmDeleteDialog
            open=confirming
            pending
            title=Signal::derive(move || tr!("finance-receipt-remove-title"))
            message=Signal::derive(move || tr!("finance-receipt-remove-confirm"))
            confirm_label=Signal::derive(move || tr!("finance-receipt-remove"))
            error=Signal::derive(move || error.get())
            on_confirm=remove
            dialog_test_id="finance-receipt-delete-dialog"
            confirm_test_id="finance-confirm-receipt-delete"
            cancel_test_id="finance-cancel-receipt-delete"
        />
    }
}

fn receipt_href(expense_id: Uuid, private: bool) -> String {
    if private {
        format!("/api/finance/private/{expense_id}/receipt")
    } else {
        format!("/api/finance/expense/{expense_id}/receipt")
    }
}

async fn upload_receipt(
    expense_id: Uuid,
    private: bool,
    input: NodeRef<leptos::html::Input>,
) -> Result<(), String> {
    #[cfg(feature = "hydrate")]
    {
        hydrate_upload(expense_id, private, input).await
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (expense_id, private, input);
        Ok(())
    }
}

async fn delete_receipt(expense_id: Uuid, private: bool) -> Result<(), String> {
    #[cfg(feature = "hydrate")]
    {
        hydrate_delete(expense_id, private).await
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (expense_id, private);
        Ok(())
    }
}

fn selected_receipt_name(input: NodeRef<leptos::html::Input>) -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        selected_file(input).map(|file| file.name())
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = input;
        None
    }
}

#[cfg(feature = "hydrate")]
fn selected_file(input: NodeRef<leptos::html::Input>) -> Option<web_sys::File> {
    input
        .get()
        .and_then(|input| input.files())
        .and_then(|files| files.get(0))
}

#[cfg(feature = "hydrate")]
async fn hydrate_upload(
    expense_id: Uuid,
    private: bool,
    input: NodeRef<leptos::html::Input>,
) -> Result<(), String> {
    let Some(file) = selected_file(input) else {
        return Ok(());
    };
    if file.size() as usize > crate::models::MAX_RECEIPT_BYTES {
        return Err("The PDF file must be 10 MB or smaller".into());
    }
    let form = web_sys::FormData::new().map_err(|_| "Choose a PDF file".to_string())?;
    form.append_with_blob_and_filename("file", &file, &file.name())
        .map_err(|_| "Choose a PDF file".to_string())?;
    send_receipt_request("POST", expense_id, private, Some(form)).await
}

#[cfg(feature = "hydrate")]
async fn hydrate_delete(expense_id: Uuid, private: bool) -> Result<(), String> {
    send_receipt_request("DELETE", expense_id, private, None).await
}

#[cfg(feature = "hydrate")]
async fn send_receipt_request(
    method: &str,
    expense_id: Uuid,
    private: bool,
    body: Option<web_sys::FormData>,
) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let opts = web_sys::RequestInit::new();
    opts.set_method(method);
    opts.set_credentials(web_sys::RequestCredentials::SameOrigin);
    if let Some(body) = body.as_ref() {
        opts.set_body(body);
    }
    let request =
        web_sys::Request::new_with_str_and_init(&receipt_href(expense_id, private), &opts)
            .map_err(|_| "Choose a PDF file".to_string())?;
    let window = web_sys::window().ok_or_else(|| "Choose a PDF file".to_string())?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Choose a PDF file".to_string())?
        .dyn_into::<web_sys::Response>()
        .map_err(|_| "Choose a PDF file".to_string())?;
    if response.ok() {
        Ok(())
    } else {
        let text = JsFuture::from(
            response
                .text()
                .map_err(|_| "Choose a PDF file".to_string())?,
        )
        .await
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_else(|| "Choose a PDF file".into());
        Err(text)
    }
}
