//! Password login and database-backed sessions.

#[cfg(feature = "ssr")]
pub(crate) mod login;
#[cfg(feature = "ssr")]
pub(crate) mod password;
#[cfg(feature = "ssr")]
pub(crate) mod session;

use crate::models::Member;
use leptos::prelude::*;

#[cfg(feature = "ssr")]
pub use crate::models::{BootstrapError, BootstrapStatus};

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
        .get(session::cookie_name())
        .map(|cookie| cookie.value().to_string())
        .unwrap_or_default();
    login::change_password(&pool, member.id, &token, &current_password, &new_password)
        .await
        .map_err(auth_error)
}

/// Returns the currently logged-in member, if any.
#[server(CurrentMember, "/api")]
pub async fn current_member() -> Result<Option<Member>, ServerFnError> {
    use axum_extra::extract::CookieJar;
    use leptos_axum::extract;

    let pool = expect_context::<crate::state::AppState>().pool;
    let jar: CookieJar = extract().await?;
    session::member_from_session(&pool, &jar).await
}

/// Deletes the current session and clears the cookie.
#[server(Logout, "/api")]
pub async fn logout() -> Result<(), ServerFnError> {
    use axum_extra::extract::CookieJar;
    use leptos_axum::extract;

    let pool = expect_context::<crate::state::AppState>().pool;
    let jar: CookieJar = extract().await?;
    if let Some(cookie) = jar.get(session::cookie_name()) {
        session::delete_session(&pool, cookie.value())
            .await
            .map_err(unavailable)?;
    }
    set_session_cookie(session::removal_cookie())
}

#[cfg(feature = "ssr")]
fn auth_error(error: login::LoginError) -> ServerFnError {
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
