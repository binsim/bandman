//! Database-backed session cookies (SSR).

use axum_extra::extract::cookie::{Cookie, SameSite};
use cookie::time::Duration;
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const COOKIE_NAME: &str = "bandman_session";
const COOKIE_SECONDS: i64 = 60 * 60 * 24 * 400;

/// The session cookie is Secure unless local development sets `COOKIE_SECURE=false`.
pub fn cookie_is_secure() -> bool {
    std::env::var("COOKIE_SECURE").ok().as_deref() != Some("false")
}

pub fn random_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn sha256_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

pub fn session_cookie(token: String) -> Cookie<'static> {
    let mut cookie = Cookie::new(COOKIE_NAME, token);
    apply_cookie_flags(&mut cookie);
    cookie.set_max_age(Duration::seconds(COOKIE_SECONDS));
    cookie
}

pub fn removal_cookie() -> Cookie<'static> {
    let mut cookie = Cookie::new(COOKIE_NAME, "");
    apply_cookie_flags(&mut cookie);
    cookie.make_removal();
    cookie
}

fn apply_cookie_flags(cookie: &mut Cookie<'static>) {
    cookie.set_http_only(true);
    cookie.set_path("/");
    cookie.set_same_site(SameSite::Lax);
    cookie.set_secure(cookie_is_secure());
}

pub async fn create_session(pool: &sqlx::PgPool, member_id: Uuid) -> Result<String, sqlx::Error> {
    purge_expired_sessions(pool).await?;
    let token = random_token();
    sqlx::query(
        r#"
        INSERT INTO sessions (token_hash, member_id, expires_at)
        VALUES ($1, $2, NOW() + INTERVAL '30 days')
        "#,
    )
    .bind(sha256_hex(&token))
    .bind(member_id)
    .execute(pool)
    .await?;
    Ok(token)
}

pub async fn purge_expired_sessions(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE expires_at <= NOW()")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_session(pool: &sqlx::PgPool, token: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(sha256_hex(token))
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_member_sessions(
    pool: &sqlx::PgPool,
    member_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE member_id = $1")
        .bind(member_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_other_sessions(
    pool: &sqlx::PgPool,
    member_id: Uuid,
    keep_token: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE member_id = $1 AND token_hash <> $2")
        .bind(member_id)
        .bind(sha256_hex(keep_token))
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn member_from_token(
    pool: &sqlx::PgPool,
    token: &str,
) -> Result<Option<crate::models::Member>, sqlx::Error> {
    let token_hash = sha256_hex(token);
    let member = sqlx::query_as::<_, crate::models::Member>(
        r#"
        SELECT m.id, m.name, m.role, m.active, m.created_at, m.last_login
        FROM sessions s
        JOIN members m ON m.id = s.member_id
        WHERE s.token_hash = $1
          AND s.expires_at > NOW()
          AND m.active = TRUE
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(pool)
    .await?;
    if member.is_some() {
        sqlx::query(
            r#"
            UPDATE sessions
            SET expires_at = NOW() + INTERVAL '30 days'
            WHERE token_hash = $1
              AND expires_at > NOW()
              AND expires_at < NOW() + INTERVAL '29 days'
            "#,
        )
        .bind(&token_hash)
        .execute(pool)
        .await?;
    }
    Ok(member)
}

pub async fn member_from_session(
    pool: &sqlx::PgPool,
    cookies: &axum_extra::extract::CookieJar,
) -> Result<Option<crate::models::Member>, leptos::prelude::ServerFnError> {
    let Some(cookie) = cookies.get(COOKIE_NAME) else {
        return Ok(None);
    };
    member_from_token(pool, cookie.value())
        .await
        .map_err(|error| {
            tracing::error!(%error, "reading a session failed");
            leptos::prelude::ServerFnError::new("unavailable")
        })
}

pub async fn require_admin() -> Result<crate::models::Member, leptos::prelude::ServerFnError> {
    let member = require_member().await?;
    if member.role != crate::models::MemberRole::Admin {
        return Err(leptos::prelude::ServerFnError::new(
            "Administrator access required",
        ));
    }
    Ok(member)
}

pub async fn require_finance_member()
-> Result<crate::models::Member, leptos::prelude::ServerFnError> {
    let member = require_member().await?;
    if !member.role.can_access_finance() {
        return Err(leptos::prelude::ServerFnError::new(
            "Finance access required",
        ));
    }
    Ok(member)
}

pub async fn require_member() -> Result<crate::models::Member, leptos::prelude::ServerFnError> {
    use axum_extra::extract::CookieJar;
    use leptos::prelude::*;
    use leptos_axum::extract;

    let pool = expect_context::<crate::state::AppState>().pool;
    let cookies: CookieJar = extract().await?;
    member_from_session(&pool, &cookies)
        .await?
        .ok_or_else(|| ServerFnError::new("Sign in to use the wishlist"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Member, MemberRole};
    use sqlx::PgPool;

    #[sqlx::test(migrations = "./migrations")]
    async fn session_round_trip_rejects_expired_and_deleted_tokens(pool: PgPool) {
        let name = format!("Session {}", Uuid::new_v4());
        let member = Member::create(&pool, &name, MemberRole::Member)
            .await
            .expect("member");
        let token = create_session(&pool, member.id).await.expect("session");

        let found = member_from_token(&pool, &token)
            .await
            .expect("lookup")
            .expect("active session");
        assert_eq!(found.id, member.id);
        assert!(
            member_from_token(&pool, "not-a-session")
                .await
                .expect("lookup")
                .is_none()
        );

        sqlx::query(
            "UPDATE sessions SET expires_at = NOW() - INTERVAL '1 second' WHERE token_hash = $1",
        )
        .bind(sha256_hex(&token))
        .execute(&pool)
        .await
        .unwrap();
        assert!(
            member_from_token(&pool, &token)
                .await
                .expect("lookup")
                .is_none()
        );

        let token = create_session(&pool, member.id).await.expect("session");
        delete_session(&pool, &token).await.expect("delete");
        assert!(
            member_from_token(&pool, &token)
                .await
                .expect("lookup")
                .is_none()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn deactivating_a_member_deletes_their_sessions(pool: PgPool) {
        let name = format!("Session off {}", Uuid::new_v4());
        let mut member = Member::create(&pool, &name, MemberRole::Member)
            .await
            .expect("member");
        let token = create_session(&pool, member.id).await.expect("session");

        member
            .update_details(&pool, &name, MemberRole::Member, false)
            .await
            .expect("deactivate");
        assert!(
            member_from_token(&pool, &token)
                .await
                .expect("lookup")
                .is_none()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn delete_other_sessions_keeps_the_current_token(pool: PgPool) {
        let name = format!("Session keep {}", Uuid::new_v4());
        let member = Member::create(&pool, &name, MemberRole::Member)
            .await
            .expect("member");
        let current = create_session(&pool, member.id).await.expect("current");
        let other = create_session(&pool, member.id).await.expect("other");

        delete_other_sessions(&pool, member.id, &current)
            .await
            .expect("delete others");
        assert!(
            member_from_token(&pool, &current)
                .await
                .expect("lookup")
                .is_some()
        );
        assert!(
            member_from_token(&pool, &other)
                .await
                .expect("lookup")
                .is_none()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn using_a_session_extends_it_once_a_day(pool: PgPool) {
        let name = format!("Session extend {}", Uuid::new_v4());
        let member = Member::create(&pool, &name, MemberRole::Member)
            .await
            .expect("member");
        let token = create_session(&pool, member.id).await.expect("session");

        sqlx::query(
            "UPDATE sessions SET expires_at = NOW() + INTERVAL '20 days' WHERE token_hash = $1",
        )
        .bind(sha256_hex(&token))
        .execute(&pool)
        .await
        .unwrap();
        assert!(
            member_from_token(&pool, &token)
                .await
                .expect("lookup")
                .is_some()
        );
        let extended: bool = sqlx::query_scalar(
            "SELECT expires_at > NOW() + INTERVAL '29 days' FROM sessions WHERE token_hash = $1",
        )
        .bind(sha256_hex(&token))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(extended, "session was not extended");

        sqlx::query(
            "UPDATE sessions SET expires_at = NOW() - INTERVAL '1 second' WHERE token_hash = $1",
        )
        .bind(sha256_hex(&token))
        .execute(&pool)
        .await
        .unwrap();
        assert!(
            member_from_token(&pool, &token)
                .await
                .expect("lookup")
                .is_none()
        );
        let expired: bool =
            sqlx::query_scalar("SELECT expires_at <= NOW() FROM sessions WHERE token_hash = $1")
                .bind(sha256_hex(&token))
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(expired, "an expired session must stay expired");
    }
}
