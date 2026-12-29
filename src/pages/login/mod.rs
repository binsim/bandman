//! Login page.

use crate::auth::{current_member, login, login_wait_seconds, safe_next_path, server_wait_seconds};
use leptos::prelude::*;
use leptos_fluent::tr;
use leptos_router::hooks::{use_navigate, use_query_map};

#[component]
pub fn LoginPage() -> impl IntoView {
    let name_input = NodeRef::<leptos::html::Input>::new();
    let password_input = NodeRef::<leptos::html::Input>::new();
    let error = RwSignal::new(Option::<String>::None);
    let pending = RwSignal::new(false);
    let show_password = RwSignal::new(false);
    let failures = RwSignal::new(0);
    let wait_left = RwSignal::new(0);
    let locked = Memo::new(move |_| pending.get() || wait_left.get() > 0);
    let navigate = use_navigate();
    let query = use_query_map();
    let signed_in = Resource::new(|| (), |_| async move { current_member().await.is_ok() });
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
    let restored_wait = RwSignal::new(false);
    Effect::new(move |_| {
        if restored_wait.get_untracked() {
            return;
        }
        restored_wait.set(true);
        if let Some((saved_failures, remaining)) = load_wait() {
            failures.set(saved_failures);
            error.set(Some("invalid".into()));
            start_wait(failures, wait_left, remaining);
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
        show_password.set(false);
        let navigate = navigate.clone();
        let next = destination();
        leptos::task::spawn_local(async move {
            match login(name_value, password_value).await {
                Ok(_) => {
                    pending.set(false);
                    clear_wait();
                    navigate(&next, Default::default());
                }
                Err(login_error) => {
                    pending.set(false);
                    let message = login_error.to_string();
                    if message.contains("invalid_credentials") {
                        error.set(Some("invalid".into()));
                        failures.update(|count| *count += 1);
                        let wait = server_wait_seconds(&message)
                            .unwrap_or_else(|| login_wait_seconds(failures.get_untracked()));
                        if wait > 0 {
                            start_wait(failures, wait_left, wait);
                        }
                    } else {
                        error.set(Some("unavailable".into()));
                    }
                }
            }
        });
    };

    view! {
        <main>
            <section class="login-page">
                <div class="login-card">
                    <div class="brand">
                        <span class="mark">"♪"</span>
                        <span class="name" data-testid="brand-name">"Bandman"</span>
                    </div>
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
                            />
                        </label>
                        <div class="field">
                            <label class="field-label" for="login-password">
                                {move || tr!("login-password-label")}
                            </label>
                            <div class="login-password-field">
                                <input
                                    id="login-password"
                                    class="input"
                                    data-testid="login-password"
                                    type=move || if show_password.get() { "text" } else { "password" }
                                    autocomplete="current-password"
                                    maxlength="128"
                                    node_ref=password_input
                                />
                                <button
                                    type="button"
                                    class="login-password-toggle"
                                    data-testid="login-show-password"
                                    aria-label=move || tr!("login-show-password")
                                    aria-pressed=move || show_password.get().to_string()
                                    on:click=move |_| show_password.update(|shown| *shown = !*shown)
                                >
                                    <crate::components::icons::EyeIcon off=show_password />
                                </button>
                            </div>
                        </div>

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
                    <p class="login-help" data-testid="login-help">{move || tr!("login-help")}</p>
                </div>
            </section>
        </main>
    }
}

fn start_wait(failures: RwSignal<i32>, wait_left: RwSignal<i32>, seconds: i32) {
    wait_left.set(seconds);
    save_wait(failures.get_untracked(), seconds);
    tick_wait(failures, wait_left);
}

fn tick_wait(failures: RwSignal<i32>, wait_left: RwSignal<i32>) {
    set_timeout(
        move || {
            let left = wait_left.get_untracked() - 1;
            wait_left.set(left.max(0));
            if left > 0 {
                save_wait(failures.get_untracked(), left);
                tick_wait(failures, wait_left);
            } else {
                clear_wait();
            }
        },
        std::time::Duration::from_secs(1),
    );
}

#[cfg(feature = "hydrate")]
const WAIT_KEY: &str = "bandman-login-wait";

fn save_wait(failures: i32, seconds: i32) {
    #[cfg(feature = "hydrate")]
    if let Some(storage) = login_storage() {
        let until = js_sys::Date::now() as i64 + i64::from(seconds) * 1000;
        let _ = storage.set_item(WAIT_KEY, &format!("{failures}:{until}"));
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (failures, seconds);
}

fn load_wait() -> Option<(i32, i32)> {
    #[cfg(feature = "hydrate")]
    {
        let value = login_storage()?.get_item(WAIT_KEY).ok()??;
        let (failures, until) = value.split_once(':')?;
        let remaining_ms = until.parse::<i64>().ok()? - js_sys::Date::now() as i64;
        if remaining_ms <= 0 {
            clear_wait();
            return None;
        }
        let remaining = ((remaining_ms + 999) / 1000) as i32;
        Some((failures.parse().ok()?, remaining.max(1)))
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

fn clear_wait() {
    #[cfg(feature = "hydrate")]
    if let Some(storage) = login_storage() {
        let _ = storage.remove_item(WAIT_KEY);
    }
}

#[cfg(feature = "hydrate")]
fn login_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
