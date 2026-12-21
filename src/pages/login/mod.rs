//! Login page.

use crate::auth::{current_member, login};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::use_navigate;

#[component]
pub fn LoginPage() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(Option::<String>::None);
    let pending = RwSignal::new(false);
    let navigate = use_navigate();
    let auth_revision = expect_context::<RwSignal<u64>>();
    let signed_in = Resource::new(|| (), |_| async move {
        current_member().await.ok().flatten().is_some()
    });

    let navigate_home = navigate.clone();
    Effect::new(move |_| {
        if signed_in.get().unwrap_or(false) {
            navigate_home("/", Default::default());
        }
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name_value = name.get();
        let password_value = password.get();
        if name_value.trim().is_empty() || password_value.is_empty() {
            error.set(Some("empty".into()));
            return;
        }
        pending.set(true);
        error.set(None);
        let navigate = navigate.clone();
        leptos::task::spawn_local(async move {
            match login(name_value, password_value).await {
                Ok(_) => {
                    pending.set(false);
                    auth_revision.update(|revision| *revision += 1);
                    navigate("/", Default::default());
                }
                Err(_) => {
                    pending.set(false);
                    error.set(Some("invalid".into()));
                }
            }
        });
    };

    view! {
        <section class="login-page">
            <div class="login-card">
                <p class="eyebrow">{move || tr!("login-eyebrow")}</p>
                <h1 class="login-title" data-testid="login-title">{move || tr!("login-title")}</h1>
                <p class="login-lead">{move || tr!("login-lead")}</p>

                <form class="login-form" data-testid="login-form" on:submit=on_submit>
                    <label class="field">
                        <span class="field-label">{move || tr!("login-name-label")}</span>
                        <input
                            class="input"
                            data-testid="login-name"
                            type="text"
                            autocomplete="username"
                            maxlength="80"
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev))
                            disabled=move || pending.get()
                        />
                    </label>
                    <label class="field">
                        <span class="field-label">{move || tr!("login-password-label")}</span>
                        <input
                            class="input"
                            data-testid="login-password"
                            type="password"
                            autocomplete="current-password"
                            maxlength="128"
                            prop:value=move || password.get()
                            on:input=move |ev| password.set(event_target_value(&ev))
                            disabled=move || pending.get()
                        />
                    </label>

                    <Show when=move || error.get().is_some()>
                        <p class="form-error" data-testid="login-error">
                            {move || match error.get().as_deref() {
                                Some("empty") => tr!("login-error-empty"),
                                Some(_) => tr!("login-error-generic"),
                                None => "".into(),
                            }}
                        </p>
                    </Show>

                    <button
                        type="submit"
                        class="btn btn-primary btn-block"
                        data-testid="login-submit"
                        disabled=move || pending.get()
                    >
                        {move || {
                            if pending.get() {
                                tr!("login-submitting")
                            } else {
                                tr!("login-submit")
                            }
                        }}
                    </button>
                </form>
            </div>
        </section>
    }
}
