//! Password checks for login, setup links, and password changes.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::{password, session};
use crate::models::Member;

#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    #[error("invalid_credentials")]
    InvalidCredentials,
    #[error("password_length")]
    PasswordLength,
    #[error("setup_invalid")]
    SetupInvalid,
    #[error("not_found")]
    NotFound,
    #[error("unavailable")]
    Unavailable,
}

fn database(error: impl std::fmt::Display) -> LoginError {
    tracing::error!(%error, "authentication database error");
    LoginError::Unavailable
}

pub async fn authenticate(pool: &PgPool, name: &str, password: &str) -> Result<Member, LoginError> {
    let name = name.trim();
    let record = if name.is_empty() {
        None
    } else {
        Member::login_record(pool, name).await.map_err(database)?
    };

    let stored_hash = record
        .as_ref()
        .filter(|_| password::password_length_ok(password))
        .and_then(|record| record.password_hash.clone());
    let verified = password::check_password(password.to_string(), stored_hash.clone())
        .await
        .map_err(|_| LoginError::Unavailable)?;
    // A missing hash still runs a dummy verification above, and must not count as a match.
    let matches = stored_hash.is_some() && verified;

    let Some(record) = record else {
        return Err(LoginError::InvalidCredentials);
    };
    if !matches {
        return reject(pool, &record).await;
    }
    if record.locked_until.is_some_and(|until| until > Utc::now()) {
        return Err(LoginError::InvalidCredentials);
    }

    Member::mark_login_success(pool, record.id)
        .await
        .map_err(database)
}

async fn reject(
    pool: &PgPool,
    record: &crate::models::credentials::LoginRecord,
) -> Result<Member, LoginError> {
    if record.locked_until.is_some_and(|until| until > Utc::now()) {
        return Err(LoginError::InvalidCredentials);
    }
    Member::record_failed_login(pool, record.id)
        .await
        .map_err(database)?;
    Err(LoginError::InvalidCredentials)
}

pub async fn change_password(
    pool: &PgPool,
    member_id: Uuid,
    current_token: &str,
    current_password: &str,
    new_password: &str,
) -> Result<(), LoginError> {
    if !password::password_length_ok(new_password) {
        return Err(LoginError::PasswordLength);
    }
    let member = Member::find_active_by_id(pool, member_id)
        .await
        .map_err(database)?
        .ok_or(LoginError::NotFound)?;
    authenticate(pool, &member.name, current_password).await?;
    let hash = password::hash_password_async(new_password.to_string())
        .await
        .map_err(|_| LoginError::Unavailable)?;
    Member::set_password_hash(pool, member_id, &hash)
        .await
        .map_err(database)?;
    session::delete_other_sessions(pool, member_id, current_token)
        .await
        .map_err(database)?;
    Ok(())
}

pub async fn member_name_for_setup_link(pool: &PgPool, token: &str) -> Result<String, LoginError> {
    if token.is_empty() {
        return Err(LoginError::SetupInvalid);
    }
    Member::member_name_for_setup_token(pool, &session::sha256_hex(token))
        .await
        .map_err(database)?
        .ok_or(LoginError::SetupInvalid)
}

pub async fn issue_setup_link(pool: &PgPool, member_id: Uuid) -> Result<String, LoginError> {
    let token = session::random_token();
    let stored = Member::store_setup_token(pool, member_id, &session::sha256_hex(&token))
        .await
        .map_err(database)?;
    if !stored {
        return Err(LoginError::NotFound);
    }
    session::delete_member_sessions(pool, member_id)
        .await
        .map_err(database)?;
    Ok(token)
}

pub async fn consume_setup_link(
    pool: &PgPool,
    token: &str,
    password: &str,
) -> Result<Member, LoginError> {
    if token.is_empty() {
        return Err(LoginError::SetupInvalid);
    }
    if !password::password_length_ok(password) {
        return Err(LoginError::PasswordLength);
    }
    member_name_for_setup_link(pool, token).await?;
    let hash = password::hash_password_async(password.to_string())
        .await
        .map_err(|_| LoginError::Unavailable)?;
    let member = Member::consume_setup_token(pool, &session::sha256_hex(token), &hash)
        .await
        .map_err(database)?
        .ok_or(LoginError::SetupInvalid)?;
    session::delete_member_sessions(pool, member.id)
        .await
        .map_err(database)?;
    Ok(member)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::password::verify_password;
    use crate::models::MemberRole;

    async fn member_with_password(pool: &PgPool, name: &str, password: &str) -> Member {
        let member = Member::create(pool, name, MemberRole::Member)
            .await
            .unwrap();
        let token = issue_setup_link(pool, member.id).await.unwrap();
        consume_setup_link(pool, &token, password).await.unwrap()
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn login_hides_unknown_names_and_resets_the_delay(pool: PgPool) {
        let name = format!("Login {}", Uuid::new_v4());
        let password = "correct-password";
        member_with_password(&pool, &name, password).await;

        assert!(matches!(
            authenticate(&pool, "nobody-here", password).await,
            Err(LoginError::InvalidCredentials)
        ));
        assert!(matches!(
            authenticate(&pool, &name, "wrong-password").await,
            Err(LoginError::InvalidCredentials)
        ));
        assert!(matches!(
            authenticate(&pool, &name, password).await,
            Err(LoginError::InvalidCredentials),
        ));

        sqlx::query("UPDATE members SET locked_until = NOW() - INTERVAL '1 second' WHERE lower(name) = lower($1)")
            .bind(&name)
            .execute(&pool)
            .await
            .unwrap();
        let member = authenticate(&pool, &name, password).await.unwrap();
        assert_eq!(member.name, name);
        let failed: i32 = sqlx::query_scalar("SELECT failed_logins FROM members WHERE id = $1")
            .bind(member.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(failed, 0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn setup_link_works_once_and_changing_password_keeps_only_the_current_session(
        pool: PgPool,
    ) {
        let name = format!("Setup {}", Uuid::new_v4());
        let member = Member::create(&pool, &name, MemberRole::Member)
            .await
            .unwrap();
        let token = issue_setup_link(&pool, member.id).await.unwrap();
        assert_eq!(
            member_name_for_setup_link(&pool, &token).await.unwrap(),
            name
        );
        assert!(matches!(
            consume_setup_link(&pool, &token, "short").await,
            Err(LoginError::PasswordLength)
        ));
        let signed_in = consume_setup_link(&pool, &token, "first-password")
            .await
            .unwrap();
        assert_eq!(signed_in.id, member.id);
        assert!(matches!(
            consume_setup_link(&pool, &token, "first-password").await,
            Err(LoginError::SetupInvalid)
        ));

        sqlx::query("UPDATE members SET setup_expires_at = NOW() - INTERVAL '1 hour', setup_token_hash = $2 WHERE id = $1")
            .bind(member.id)
            .bind(session::sha256_hex("expired-token"))
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            consume_setup_link(&pool, "expired-token", "another-password").await,
            Err(LoginError::SetupInvalid)
        ));

        let current = session::create_session(&pool, member.id).await.unwrap();
        let other = session::create_session(&pool, member.id).await.unwrap();
        assert!(matches!(
            change_password(
                &pool,
                member.id,
                &current,
                "wrong-password",
                "second-password"
            )
            .await,
            Err(LoginError::InvalidCredentials)
        ));
        sqlx::query("UPDATE members SET locked_until = NOW() - INTERVAL '1 second' WHERE id = $1")
            .bind(member.id)
            .execute(&pool)
            .await
            .unwrap();
        change_password(
            &pool,
            member.id,
            &current,
            "first-password",
            "second-password",
        )
        .await
        .unwrap();

        let hash: String = sqlx::query_scalar("SELECT password_hash FROM members WHERE id = $1")
            .bind(member.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(verify_password("second-password", &hash));
        assert!(
            session::member_from_token(&pool, &current)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            session::member_from_token(&pool, &other)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn issuing_a_setup_link_deletes_existing_sessions(pool: PgPool) {
        let name = format!("Reset {}", Uuid::new_v4());
        let member = member_with_password(&pool, &name, "first-password").await;
        let token = session::create_session(&pool, member.id).await.unwrap();
        issue_setup_link(&pool, member.id).await.unwrap();
        assert!(
            session::member_from_token(&pool, &token)
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            issue_setup_link(&pool, Uuid::new_v4()).await,
            Err(LoginError::NotFound)
        ));
    }
}
