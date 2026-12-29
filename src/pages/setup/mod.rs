//! One-time setup link: the member chooses a password and is signed in.

use crate::auth::{password_length_ok, set_password_with_setup_link, setup_link_member};
use crate::components::password_strength::PasswordStrengthMeter;
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_meta::Meta;
use leptos_router::hooks::{use_navigate, use_params_map};

#[component]
pub fn SetupPage() -> impl IntoView {
    let params = use_params_map();
    let token =
        RwSignal::new(params.with_untracked(|params| params.get("token").unwrap_or_default()));
    let error = RwSignal::new(Option::<String>::None);
    let pending = RwSignal::new(false);
    let member_name = Resource::new(
        move || token.get(),
        |token| async move {
            if token.is_empty() {
                return Err("setup_invalid".to_string());
            }
            setup_link_member(token)
                .await
                .map_err(|error| error.to_string())
        },
    );

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        if token.get().is_empty() {
            return;
        }
        if let Some(window) = web_sys::window()
            && let Ok(history) = window.history()
        {
            let _ =
                history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some("/setup"));
        }
    });

    view! {
        <Meta name="referrer" content="no-referrer"/>
        <main>
            <section class="login-page">
                <div class="login-card">
                    <div class="brand">
                        <span class="mark">"♪"</span>
                        <span class="name" data-testid="brand-name">"Bandman"</span>
                    </div>
                    <p class="eyebrow">{move || tr!("login-eyebrow")}</p>
                    <h1 class="login-title" data-testid="setup-title">{move || tr!("setup-title")}</h1>
                    <Suspense fallback=move || view! { <p class="muted">{move || tr!("setup-loading")}</p> }>
                        {move || match member_name.get() {
                            Some(Ok(name)) => view! {
                                <SetupForm name token error pending />
                            }.into_any(),
                            Some(Err(_)) => view! {
                                <p class="form-error" data-testid="setup-error" role="alert">{move || tr!("setup-invalid")}</p>
                            }.into_any(),
                            None => view! { <p class="muted">{move || tr!("setup-loading")}</p> }.into_any(),
                        }}
                    </Suspense>
                </div>
            </section>
        </main>
    }
}

#[component]
fn SetupForm(
    name: String,
    token: RwSignal<String>,
    error: RwSignal<Option<String>>,
    pending: RwSignal<bool>,
) -> impl IntoView {
    let password = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());
    let password_input = NodeRef::<leptos::html::Input>::new();
    let confirm_input = NodeRef::<leptos::html::Input>::new();
    let navigate = use_navigate();
    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let password_value = password_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        let confirm_value = confirm_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        password.set(password_value.clone());
        confirm.set(confirm_value.clone());
        if !password_length_ok(&password_value) {
            error.set(Some("password_length".into()));
            return;
        }
        if password_value != confirm_value {
            error.set(Some("mismatch".into()));
            return;
        }
        let token_value = token.get_untracked();
        pending.set(true);
        error.set(None);
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match set_password_with_setup_link(token_value, password_value).await {
                Ok(_) => {
                    navigate("/", Default::default());
                }
                Err(error_value) => {
                    pending.set(false);
                    error.set(Some(error_value.to_string()));
                }
            }
        });
    };

    view! {
        <p class="login-lead" data-testid="setup-greeting">
            {move || tr!("setup-greeting", { "name" => name.clone() })}
        </p>
        <form class="login-form" data-testid="setup-form" on:submit=on_submit>
            <label class="field">
                <span class="field-label">{move || tr!("setup-password-label")}</span>
                <input
                    class="input"
                    data-testid="setup-password"
                    type="password"
                    autocomplete="new-password"
                    maxlength="128"
                    node_ref=password_input
                    on:input=move |event| password.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
            </label>
            <PasswordStrengthMeter password />
            <label class="field">
                <span class="field-label">{move || tr!("setup-confirm-label")}</span>
                <input
                    class="input"
                    data-testid="setup-confirm"
                    type="password"
                    autocomplete="new-password"
                    maxlength="128"
                    node_ref=confirm_input
                    on:input=move |event| confirm.set(event_target_value(&event))
                    disabled=move || pending.get()
                />
            </label>
            <Show when=move || error.get().is_some()>
                <p class="form-error" data-testid="setup-error" role="alert">
                    {move || setup_error_message(error.get().as_deref())}
                </p>
            </Show>
            <button
                type="submit"
                class="btn btn-primary btn-block"
                data-testid="setup-submit"
                disabled=move || pending.get()
            >
                {move || if pending.get() { tr!("setup-submitting") } else { tr!("setup-submit") }}
            </button>
        </form>
    }
}

fn setup_error_message(error: Option<&str>) -> String {
    match error {
        Some("mismatch") => tr!("setup-mismatch"),
        Some(message) if message.contains("password_length") => tr!("setup-too-short"),
        Some(message) if message.contains("setup_invalid") => tr!("setup-invalid"),
        Some(_) => tr!("setup-error-generic"),
        None => String::new(),
    }
}
