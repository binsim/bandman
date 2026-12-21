//! Signed-in members change their own password here.

use crate::auth::change_password;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[component]
pub fn ChangePasswordPage() -> impl IntoView {
    let current_input = NodeRef::<leptos::html::Input>::new();
    let new_input = NodeRef::<leptos::html::Input>::new();
    let confirm_input = NodeRef::<leptos::html::Input>::new();
    let error = RwSignal::new(Option::<String>::None);
    let success = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let navigate = use_navigate();
    let signed_in = Resource::new(
        || (),
        |_| async move { crate::auth::current_member().await.ok().flatten().is_some() },
    );

    Effect::new(move |_| {
        if signed_in.get() == Some(false) {
            navigate("/login", Default::default());
        }
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        success.set(false);
        let current_value = input_value(current_input);
        let new_value = input_value(new_input);
        let confirm_value = input_value(confirm_input);
        if new_value != confirm_value {
            error.set(Some("mismatch".into()));
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match change_password(current_value, new_value).await {
                Ok(()) => {
                    clear_input(current_input);
                    clear_input(new_input);
                    clear_input(confirm_input);
                    success.set(true);
                }
                Err(error_value) => error.set(Some(error_value.to_string())),
            }
            pending.set(false);
        });
    };

    view! {
        <section class="login-page">
            <div class="login-card">
                <h1 class="login-title" data-testid="account-password-title">
                    {move || tr!("account-password-title")}
                </h1>
                <p class="login-lead">{move || tr!("account-password-lead")}</p>
                <form class="login-form" data-testid="account-password-form" on:submit=on_submit>
                    <label class="field">
                        <span class="field-label">{move || tr!("account-current-label")}</span>
                        <input
                            class="input"
                            data-testid="account-current"
                            type="password"
                            autocomplete="current-password"
                            maxlength="128"
                            node_ref=current_input
                            disabled=move || pending.get()
                        />
                    </label>
                    <label class="field">
                        <span class="field-label">{move || tr!("account-new-label")}</span>
                        <input
                            class="input"
                            data-testid="account-new"
                            type="password"
                            autocomplete="new-password"
                            maxlength="128"
                            node_ref=new_input
                            disabled=move || pending.get()
                        />
                    </label>
                    <label class="field">
                        <span class="field-label">{move || tr!("account-confirm-label")}</span>
                        <input
                            class="input"
                            data-testid="account-confirm"
                            type="password"
                            autocomplete="new-password"
                            maxlength="128"
                            node_ref=confirm_input
                            disabled=move || pending.get()
                        />
                    </label>
                    <Show when=move || error.get().is_some()>
                        <p class="form-error" data-testid="account-password-error">
                            {move || account_error_message(error.get().as_deref())}
                        </p>
                    </Show>
                    <Show when=move || success.get()>
                        <p class="form-success" data-testid="account-password-success">
                            {move || tr!("account-password-success")}
                        </p>
                    </Show>
                    <button
                        type="submit"
                        class="btn btn-primary btn-block"
                        data-testid="account-password-submit"
                        disabled=move || pending.get()
                    >
                        {move || if pending.get() {
                            tr!("account-password-submitting")
                        } else {
                            tr!("account-password-submit")
                        }}
                    </button>
                </form>
            </div>
        </section>
    }
}

fn input_value(input: NodeRef<leptos::html::Input>) -> String {
    input.get().map(|input| input.value()).unwrap_or_default()
}

fn clear_input(input: NodeRef<leptos::html::Input>) {
    if let Some(input) = input.get() {
        input.set_value("");
    }
}

fn account_error_message(error: Option<&str>) -> String {
    match error {
        Some("mismatch") => tr!("setup-mismatch"),
        Some(message) if message.contains("password_length") => tr!("setup-too-short"),
        Some(message) if message.contains("invalid_credentials") => tr!("account-error-current"),
        Some(_) => tr!("account-error-generic"),
        None => String::new(),
    }
}
