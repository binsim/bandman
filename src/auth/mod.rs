//! Password login and database-backed sessions.

#[cfg(feature = "ssr")]
pub(crate) mod login;
#[cfg(feature = "ssr")]
pub(crate) mod password;
#[cfg(feature = "ssr")]
pub(crate) mod session;

pub const UNAUTHENTICATED: &str = "unauthenticated";
/// Missing session on `/api` requests. Distinct from login `401` and finance `403`.
pub const UNAUTHENTICATED_STATUS: u16 = 419;

use crate::models::Member;
use leptos::prelude::*;

pub const MIN_PASSWORD_CHARS: usize = 10;
pub const MAX_PASSWORD_CHARS: usize = 128;
pub const STRONG_PASSWORD_CHARS: usize = 15;
pub const STRONG_UNIQUE_CHARS: usize = 8;

#[cfg(feature = "ssr")]
pub use crate::models::{BootstrapError, BootstrapStatus};

pub fn password_length_ok(password: &str) -> bool {
    let length = password.chars().count();
    (MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&length)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordStrength {
    Weak,
    Fair,
    Strong,
}

pub fn password_strength(password: &str) -> PasswordStrength {
    if !password_length_ok(password) {
        return PasswordStrength::Weak;
    }
    let unique = {
        let mut chars: Vec<char> = password.chars().collect();
        chars.sort_unstable();
        chars.dedup();
        chars.len()
    };
    if password.chars().count() >= STRONG_PASSWORD_CHARS && unique >= STRONG_UNIQUE_CHARS {
        PasswordStrength::Strong
    } else {
        PasswordStrength::Fair
    }
}

/// Wait after `failures` rejected logins: none for the first four, then 1s, 2s, 4s, … up to 5 minutes.
pub fn login_wait_seconds(failures: i32) -> i32 {
    if failures < 5 {
        return 0;
    }
    let exponent = (failures - 5).clamp(0, 9) as u32;
    (1i32 << exponent).min(5 * 60)
}

pub fn safe_next_path(next: &str) -> Option<&str> {
    let next = next.trim();
    if next.starts_with('/')
        && !next.starts_with("//")
        && !next.contains('\\')
        && !next.chars().any(char::is_control)
        && !next.starts_with("/login")
        && !next.starts_with("/setup")
    {
        Some(next)
    } else {
        None
    }
}

/// Remaining lock seconds from a server error such as `invalid_credentials:12`.
pub fn server_wait_seconds(message: &str) -> Option<i32> {
    message
        .rsplit("invalid_credentials:")
        .next()
        .filter(|value| *value != message)
        .and_then(|value| {
            value
                .chars()
                .take_while(|ch| ch.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok()
        })
        .filter(|seconds| *seconds > 0)
}

pub fn login_href_with_search(pathname: &str, search: &str) -> String {
    let search = search.trim_start_matches('?');
    let next = if search.is_empty() {
        pathname.to_string()
    } else {
        format!("{pathname}?{search}")
    };
    match safe_next_path(&next) {
        Some(path) => format!("/login?next={}", encode_query(path)),
        None => "/login".to_string(),
    }
}

pub fn is_public_path(path: &str) -> bool {
    path == "/login" || path == "/setup" || path.starts_with("/setup/")
}

#[cfg(feature = "hydrate")]
static FETCH_REDIRECT_INSTALLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "hydrate")]
pub(crate) fn install_unauthenticated_redirect() {
    use std::sync::atomic::Ordering;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen_futures::JsFuture;

    if FETCH_REDIRECT_INSTALLED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(original) = js_sys::Reflect::get(&window, &"fetch".into()) else {
        return;
    };
    let Ok(original) = original.dyn_into::<js_sys::Function>() else {
        return;
    };

    let fetch_this = window.clone();
    let wrapper = Closure::wrap(Box::new(
        move |input: wasm_bindgen::JsValue, init: wasm_bindgen::JsValue| {
            let promise = original
                .call2(&fetch_this, &input, &init)
                .unwrap_or_else(|_| {
                    js_sys::Promise::reject(&wasm_bindgen::JsValue::UNDEFINED).into()
                });
            let promise = js_sys::Promise::from(promise);
            wasm_bindgen_futures::future_to_promise(async move {
                let response = JsFuture::from(promise).await?;
                let response: web_sys::Response = response.dyn_into()?;
                if response.status() == UNAUTHENTICATED_STATUS && redirect_to_login() {
                    // Keep the failed call from painting while the browser opens login.
                    std::future::pending::<Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>>()
                        .await
                } else {
                    Ok(response.into())
                }
            })
        },
    )
        as Box<dyn FnMut(wasm_bindgen::JsValue, wasm_bindgen::JsValue) -> js_sys::Promise>);

    let _ = js_sys::Reflect::set(&window, &"fetch".into(), wrapper.as_ref());
    wrapper.forget();
}

#[cfg(feature = "hydrate")]
pub(crate) fn redirect_to_login() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let location = window.location();
    let pathname = location.pathname().unwrap_or_else(|_| "/".to_string());
    if is_public_path(&pathname) {
        return false;
    }
    let search = location.search().unwrap_or_default();
    let href = login_href_with_search(&pathname, &search);
    location.set_href(&href).is_ok()
}

#[cfg(feature = "ssr")]
pub(crate) fn unauthenticated_error() -> ServerFnError {
    use axum::http::request::Parts;
    use leptos_axum::ResponseOptions;

    // Page SSR shares ResponseOptions with the document, so only `/api` may return 419.
    let is_api = use_context::<Parts>().is_some_and(|parts| parts.uri.path().starts_with("/api/"));
    if is_api && let Some(response) = use_context::<ResponseOptions>() {
        response.set_status(
            axum::http::StatusCode::from_u16(UNAUTHENTICATED_STATUS).expect("valid status"),
        );
    }
    ServerFnError::new(UNAUTHENTICATED)
}

fn encode_query(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// The session cookie is Secure unless `COOKIE_SECURE=false`.
#[cfg(feature = "ssr")]
pub fn cookie_is_secure() -> bool {
    session::cookie_is_secure()
}

/// Builds the dummy Argon2 hash so the first rejected login is not slower.
#[cfg(feature = "ssr")]
pub fn warm_password_hasher() {
    password::warm_dummy_hash();
}

/// Creates the first admin from `ADMIN_NAME` and `ADMIN_PASSWORD` when no admin has a password yet.
#[cfg(feature = "ssr")]
pub async fn bootstrap_admin(
    pool: &sqlx::PgPool,
) -> Result<Option<BootstrapStatus>, BootstrapError> {
    let name = nonempty_env("ADMIN_NAME");
    let password = nonempty_env("ADMIN_PASSWORD");
    match (name, password) {
        (None, None) => {
            if !Member::active_admin_has_password(pool)
                .await
                .map_err(|error| BootstrapError::Database(error.to_string()))?
            {
                tracing::warn!(
                    "No admin has a password. Set ADMIN_NAME and ADMIN_PASSWORD to create the first admin."
                );
            }
            Ok(None)
        }
        (Some(name), Some(password)) => {
            let status = Member::bootstrap_admin(pool, &name, &password).await?;
            match status {
                BootstrapStatus::Applied => {
                    tracing::info!("Created the admin account from ADMIN_NAME");
                }
                BootstrapStatus::AlreadyConfigured => {
                    tracing::warn!(
                        "An admin already has a password. Remove ADMIN_PASSWORD from the environment."
                    );
                }
            }
            Ok(Some(status))
        }
        _ => Err(BootstrapError::IncompleteEnvironment),
    }
}

#[cfg(feature = "ssr")]
fn nonempty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Logs in with a member name and password.
#[server(Login, "/api")]
pub async fn login(name: String, password: String) -> Result<Member, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = login::authenticate(&pool, &name, &password)
        .await
        .map_err(auth_error)?;
    let token = session::create_session(&pool, member.id)
        .await
        .map_err(unavailable)?;
    set_session_cookie(session::session_cookie(token))?;
    Ok(member)
}

/// Returns the member name for a one-time setup link.
#[server(SetupLinkMember, "/api")]
pub async fn setup_link_member(token: String) -> Result<String, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    login::member_name_for_setup_link(&pool, &token)
        .await
        .map_err(auth_error)
}

/// Sets a password from a one-time setup link and signs that member in.
#[server(SetPasswordWithSetupLink, "/api")]
pub async fn set_password_with_setup_link(
    token: String,
    password: String,
) -> Result<Member, ServerFnError> {
    let pool = expect_context::<crate::state::AppState>().pool;
    let member = login::consume_setup_link(&pool, &token, &password)
        .await
        .map_err(auth_error)?;
    let session = session::create_session(&pool, member.id)
        .await
        .map_err(unavailable)?;
    set_session_cookie(session::session_cookie(session))?;
    Ok(member)
}

/// Changes the signed-in member's password and signs out their other sessions.
#[server(ChangePassword, "/api")]
pub async fn change_password(
    current_password: String,
    new_password: String,
) -> Result<(), ServerFnError> {
    use axum_extra::extract::CookieJar;
    use leptos_axum::extract;

    let pool = expect_context::<crate::state::AppState>().pool;
    let member = session::require_member().await?;
    let jar: CookieJar = extract().await?;
    let token = jar
        .get(session::COOKIE_NAME)
        .map(|cookie| cookie.value().to_string())
        .unwrap_or_default();
    login::change_password(&pool, member.id, &token, &current_password, &new_password)
        .await
        .map_err(auth_error)
}

/// Returns the currently logged-in member.
#[server(CurrentMember, "/api")]
pub async fn current_member() -> Result<Member, ServerFnError> {
    session::require_member().await
}

/// Deletes the current session and clears the cookie.
#[server(Logout, "/api")]
pub async fn logout() -> Result<(), ServerFnError> {
    use axum_extra::extract::CookieJar;
    use leptos_axum::extract;

    let pool = expect_context::<crate::state::AppState>().pool;
    let jar: CookieJar = extract().await?;
    if let Some(cookie) = jar.get(session::COOKIE_NAME) {
        session::delete_session(&pool, cookie.value())
            .await
            .map_err(unavailable)?;
    }
    set_session_cookie(session::removal_cookie())
}

#[cfg(feature = "ssr")]
pub(crate) fn auth_error(error: login::LoginError) -> ServerFnError {
    use leptos_axum::ResponseOptions;

    if let Some(response) = use_context::<ResponseOptions>() {
        response.set_status(match error {
            login::LoginError::InvalidCredentials | login::LoginError::Locked(_) => {
                axum::http::StatusCode::UNAUTHORIZED
            }
            login::LoginError::PasswordLength
            | login::LoginError::SetupInvalid
            | login::LoginError::OwnAccount => axum::http::StatusCode::BAD_REQUEST,
            login::LoginError::NotFound => axum::http::StatusCode::NOT_FOUND,
            login::LoginError::Unavailable => axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        });
    }
    ServerFnError::new(error.to_string())
}

#[cfg(feature = "ssr")]
fn unavailable(error: impl std::fmt::Display) -> ServerFnError {
    tracing::error!(%error, "authentication request failed");
    ServerFnError::new("unavailable")
}

#[cfg(feature = "ssr")]
fn set_session_cookie(
    cookie: axum_extra::extract::cookie::Cookie<'static>,
) -> Result<(), ServerFnError> {
    use leptos_axum::ResponseOptions;

    let response = expect_context::<ResponseOptions>();
    response.insert_header(
        axum::http::header::SET_COOKIE,
        axum::http::HeaderValue::from_str(&cookie.to_string())
            .map_err(|error| ServerFnError::new(error.to_string()))?,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_passwords_between_10_and_128_characters() {
        assert!(password_length_ok("1234567890"));
        assert!(password_length_ok(&"é".repeat(128)));
        assert!(!password_length_ok("short"));
        assert!(!password_length_ok(&"a".repeat(129)));
    }

    #[test]
    fn password_strength_uses_length_and_variety() {
        assert_eq!(password_strength("123456789"), PasswordStrength::Weak);
        assert_eq!(password_strength("1234567890"), PasswordStrength::Fair);
        assert_eq!(password_strength("abcdefghijklmn"), PasswordStrength::Fair);
        assert_eq!(
            password_strength("abcdefghijklmno"),
            PasswordStrength::Strong
        );
        assert_eq!(password_strength(&"a".repeat(15)), PasswordStrength::Fair);
        assert_eq!(
            password_strength(&"abcdefgh".repeat(16)),
            PasswordStrength::Strong
        );
        assert_eq!(password_strength(&"a".repeat(129)), PasswordStrength::Weak);
    }

    #[test]
    fn login_wait_starts_on_the_fifth_failure() {
        assert_eq!(login_wait_seconds(4), 0);
        assert_eq!(login_wait_seconds(5), 1);
        assert_eq!(login_wait_seconds(6), 2);
        assert_eq!(login_wait_seconds(13), 256);
        assert_eq!(login_wait_seconds(14), 300);
        assert_eq!(login_wait_seconds(40), 300);
    }

    #[test]
    fn server_wait_seconds_reads_the_lock_suffix() {
        assert_eq!(server_wait_seconds("invalid_credentials:12"), Some(12));
        assert_eq!(
            server_wait_seconds("error running server function: invalid_credentials:3"),
            Some(3)
        );
        assert_eq!(server_wait_seconds("invalid_credentials"), None);
        assert_eq!(server_wait_seconds("invalid_credentials:0"), None);
        assert_eq!(server_wait_seconds("unavailable"), None);
    }

    #[test]
    fn next_path_allows_only_local_app_paths() {
        assert_eq!(safe_next_path("/wishlist"), Some("/wishlist"));
        assert_eq!(safe_next_path("/song/1"), Some("/song/1"));
        assert_eq!(safe_next_path("https://evil.example"), None);
        assert_eq!(safe_next_path("//evil.example"), None);
        assert_eq!(safe_next_path("/\\evil.example"), None);
        assert_eq!(safe_next_path("/login"), None);
        assert_eq!(safe_next_path("/setup/token"), None);
        assert_eq!(
            login_href_with_search("/wishlist", ""),
            "/login?next=/wishlist"
        );
        assert_eq!(
            login_href_with_search("/song/1", "from=plan"),
            "/login?next=/song/1%3Ffrom%3Dplan"
        );
        assert_eq!(login_href_with_search("/setup/secret", ""), "/login");
        assert_eq!(
            login_href_with_search("/song/1", "?from=plan"),
            "/login?next=/song/1%3Ffrom%3Dplan"
        );
        assert!(is_public_path("/login"));
        assert!(is_public_path("/setup"));
        assert!(is_public_path("/setup/token"));
        assert!(!is_public_path("/plan"));
    }
}
