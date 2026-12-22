//! Login page.

use crate::auth::{current_member, login, login_wait_seconds, safe_next_path};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_query_map};

#[component]
pub fn LoginPage() -> impl IntoView {
    let name_input = NodeRef::<leptos::html::Input>::new();
    let password_input = NodeRef::<leptos::html::Input>::new();
    let error = RwSignal::new(Option::<String>::None);
    let pending = RwSignal::new(false);
    let failures = RwSignal::new(0);
    let wait_left = RwSignal::new(0);
    let locked = Memo::new(move |_| pending.get() || wait_left.get() > 0);
    let navigate = use_navigate();
    let query = use_query_map();
    let auth_revision = expect_context::<RwSignal<u64>>();
    let signed_in = Resource::new(
        || (),
        |_| async move { current_member().await.ok().flatten().is_some() },
    );
    let destination = move || {
        query.with(|query| {
            query
                .get("next")
                .as_deref()
                .and_then(safe_next_path)
                .unwrap_or("/")
                .to_string()
        })
    };

    let navigate_after = navigate.clone();
    Effect::new(move |_| {
        if signed_in.get().unwrap_or(false) {
            navigate_after(&destination(), Default::default());
        }
    });

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if pending.get_untracked() || wait_left.get_untracked() > 0 {
            return;
        }
        let name_value = name_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        let password_value = password_input
            .get()
            .map(|input| input.value())
            .unwrap_or_default();
        if name_value.trim().is_empty() || password_value.is_empty() {
            error.set(Some("empty".into()));
            return;
        }
        pending.set(true);
        error.set(None);
        let navigate = navigate.clone();
        let next = destination();
        leptos::task::spawn_local(async move {
            match login(name_value, password_value).await {
                Ok(_) => {
                    pending.set(false);
                    auth_revision.update(|revision| *revision += 1);
                    navigate(&next, Default::default());
                }
                Err(login_error) => {
                    pending.set(false);
                    if login_error.to_string().contains("invalid_credentials") {
                        error.set(Some("invalid".into()));
                        failures.update(|count| *count += 1);
                        let wait = login_wait_seconds(failures.get_untracked());
                        if wait > 0 {
                            start_wait(wait_left, wait);
                        }
                    } else {
                        error.set(Some("unavailable".into()));
                    }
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
                            node_ref=name_input
                            disabled=locked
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
                            node_ref=password_input
                            disabled=locked
                        />
                    </label>

                    <Show when=move || error.get().is_some()>
                        <p class="form-error" data-testid="login-error" role="alert">
                            {move || match error.get().as_deref() {
                                Some("empty") => tr!("login-error-empty"),
                                Some("unavailable") => tr!("login-error-unavailable"),
                                Some(_) => tr!("login-error-generic"),
                                None => "".into(),
                            }}
                        </p>
                    </Show>

                    <button
                        type="submit"
                        class="btn btn-primary btn-block"
                        data-testid="login-submit"
                        disabled=locked
                    >
                        {move || {
                            if pending.get() {
                                tr!("login-submitting")
                            } else if locked.get() && !pending.get() {
                                tr!("login-wait", { "seconds" => wait_left.get().to_string() })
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

fn start_wait(wait_left: RwSignal<i32>, seconds: i32) {
    wait_left.set(seconds);
    tick_wait(wait_left);
}

fn tick_wait(wait_left: RwSignal<i32>) {
    set_timeout(
        move || {
            let left = wait_left.get_untracked() - 1;
            wait_left.set(left.max(0));
            if left > 0 {
                tick_wait(wait_left);
            }
        },
        std::time::Duration::from_secs(1),
    );
}
