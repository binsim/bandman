//! Signed-in members change their own password here.

use crate::auth::{change_password, login_href, password_length_ok, server_wait_seconds};
use crate::components::password_strength::PasswordStrengthMeter;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_location, use_navigate};

#[component]
pub fn ChangePasswordPage() -> impl IntoView {
    let current = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());
    let current_input = NodeRef::<leptos::html::Input>::new();
    let new_input = NodeRef::<leptos::html::Input>::new();
    let confirm_input = NodeRef::<leptos::html::Input>::new();
    let error = RwSignal::new(Option::<String>::None);
    let success = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let navigate = use_navigate();
    let pathname = use_location().pathname;
    let signed_in = Resource::new(
        || (),
        |_| async move { crate::auth::current_member().await.ok().flatten().is_some() },
    );

    Effect::new(move |_| {
        if signed_in.get() == Some(false) {
            navigate(&login_href(&pathname.get()), Default::default());
        }
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        success.set(false);
        let current_value = current_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        let new_value = new_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        let confirm_value = confirm_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        current.set(current_value.clone());
        new_password.set(new_value.clone());
        confirm.set(confirm_value.clone());
        if !password_length_ok(&new_value) {
            error.set(Some("password_length".into()));
            return;
        }
        if new_value != confirm_value {
            error.set(Some("mismatch".into()));
            return;
        }
        pending.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match change_password(current_value, new_value).await {
                Ok(()) => {
                    current.set(String::new());
                    new_password.set(String::new());
                    confirm.set(String::new());
                    if let Some(input) = current_input.get() {
                        input.set_value("");
                    }
                    if let Some(input) = new_input.get() {
                        input.set_value("");
                    }
                    if let Some(input) = confirm_input.get() {
                        input.set_value("");
                    }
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
                            on:input=move |event| current.set(event_target_value(&event))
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
                            on:input=move |event| new_password.set(event_target_value(&event))
                            disabled=move || pending.get()
                        />
                    </label>
                    <PasswordStrengthMeter password=new_password />
                    <label class="field">
                        <span class="field-label">{move || tr!("account-confirm-label")}</span>
                        <input
                            class="input"
                            data-testid="account-confirm"
                            type="password"
                            autocomplete="new-password"
                            maxlength="128"
                            node_ref=confirm_input
                            on:input=move |event| confirm.set(event_target_value(&event))
                            disabled=move || pending.get()
                        />
                    </label>
                    <Show when=move || error.get().is_some()>
                        <p class="form-error" data-testid="account-password-error" role="alert">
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

fn account_error_message(error: Option<&str>) -> String {
    let Some(message) = error else {
        return String::new();
    };
    if message == "mismatch" {
        tr!("setup-mismatch")
    } else if message.contains("password_length") {
        tr!("setup-too-short")
    } else if let Some(seconds) = server_wait_seconds(message) {
        tr!("account-error-locked", { "seconds" => seconds.to_string() })
    } else if message.contains("invalid_credentials") {
        tr!("account-error-current")
    } else {
        tr!("account-error-generic")
    }
}
