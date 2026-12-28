//! Password, login-lock, and setup-link columns. These values are never part of [`Member`].

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::member::{Member, MemberError, validate_member_name};

const SEEDED_ADMIN_ID: Uuid = uuid::uuid!("00000000-0000-4000-8000-000000000001");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapStatus {
    Applied,
    AlreadyConfigured,
}

#[derive(Debug, thiserror::Error)]
pub enum BootstrapError {
    #[error("The seeded admin account is missing")]
    MissingSeedAdmin,
    #[error("ADMIN_NAME must be 1-80 characters and contain no control characters")]
    InvalidName,
    #[error("ADMIN_NAME is already used by another member")]
    DuplicateName,
    #[error("ADMIN_PASSWORD must be 10-128 characters")]
    PasswordLength,
    #[error("Password hashing failed")]
    PasswordHash,
    #[error("Set both ADMIN_NAME and ADMIN_PASSWORD, or neither")]
    IncompleteEnvironment,
    #[error("Database error: {0}")]
    Database(String),
}

impl From<MemberError> for BootstrapError {
    fn from(error: MemberError) -> Self {
        match error {
            MemberError::InvalidName => Self::InvalidName,
            MemberError::DuplicateName => Self::DuplicateName,
            other => Self::Database(other.to_string()),
        }
    }
}

impl From<sqlx::Error> for BootstrapError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.to_string())
    }
}

#[derive(Debug)]
pub(crate) struct LoginRecord {
    pub id: Uuid,
    pub password_hash: Option<String>,
    pub locked_until: Option<DateTime<Utc>>,
}

impl Member {
    pub async fn active_admin_has_password(pool: &PgPool) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM members
                WHERE active AND role = 'admin' AND password_hash IS NOT NULL
            )
            "#,
        )
        .fetch_one(pool)
        .await
    }

    pub async fn bootstrap_admin(
        pool: &PgPool,
        name: &str,
        password: &str,
    ) -> Result<BootstrapStatus, BootstrapError> {
        if Self::active_admin_has_password(pool).await? {
            return Ok(BootstrapStatus::AlreadyConfigured);
        }
        let name = validate_member_name(name)?;
        if !crate::auth::password_length_ok(password) {
            return Err(BootstrapError::PasswordLength);
        }
        let password_hash = crate::auth::password::hash_password_async(password.to_string())
            .await
            .map_err(|_| BootstrapError::PasswordHash)?;

        Self::bootstrap_admin_once(pool, &name, &password_hash).await
    }

    async fn bootstrap_admin_once(
        pool: &PgPool,
        name: &str,
        password_hash: &str,
    ) -> Result<BootstrapStatus, BootstrapError> {
        let mut transaction = Self::begin_member_mutation(pool).await?;
        if Self::active_admin_has_password_in(&mut transaction).await? {
            transaction.commit().await?;
            return Ok(BootstrapStatus::AlreadyConfigured);
        }

        let name_taken: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM members WHERE lower(name) = lower($1) AND id <> $2)",
        )
        .bind(name)
        .bind(SEEDED_ADMIN_ID)
        .fetch_one(&mut *transaction)
        .await?;
        if name_taken {
            return Err(BootstrapError::DuplicateName);
        }

        let updated = sqlx::query(
            r#"
            UPDATE members
            SET name = $1,
                password_hash = $2,
                failed_logins = 0,
                locked_until = NULL,
                setup_token_hash = NULL,
                setup_expires_at = NULL
            WHERE id = $3
            "#,
        )
        .bind(name)
        .bind(password_hash)
        .bind(SEEDED_ADMIN_ID)
        .execute(&mut *transaction)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(BootstrapError::MissingSeedAdmin);
        }
        transaction.commit().await?;
        Ok(BootstrapStatus::Applied)
    }

    async fn active_admin_has_password_in(
        transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM members
                WHERE active AND role = 'admin' AND password_hash IS NOT NULL
            )
            "#,
        )
        .fetch_one(&mut **transaction)
        .await
    }

    pub(crate) async fn login_lock_until(
        pool: &PgPool,
        name: &str,
    ) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT locked_until FROM members WHERE lower(name) = lower($1) AND active = TRUE",
        )
        .bind(name)
        .fetch_optional(pool)
        .await
        .map(Option::flatten)
    }

    /// Counts one login attempt before the password is checked.
    /// Returns `None` when the name is unknown, inactive, or currently locked.
    pub(crate) async fn begin_login_attempt(
        pool: &PgPool,
        name: &str,
    ) -> Result<Option<LoginRecord>, sqlx::Error> {
        let row: Option<(Uuid, Option<String>, Option<DateTime<Utc>>)> = sqlx::query_as(
            r#"
            UPDATE members
            SET failed_logins = failed_logins + 1,
                locked_until = CASE
                    WHEN failed_logins < 4 THEN NULL
                    ELSE NOW() + LEAST(300, power(2, LEAST(failed_logins - 4, 9))) * INTERVAL '1 second'
                END
            WHERE lower(name) = lower($1)
              AND active = TRUE
              AND (locked_until IS NULL OR locked_until <= NOW())
            RETURNING id, password_hash, locked_until
            "#,
        )
        .bind(name)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|(id, password_hash, locked_until)| LoginRecord {
            id,
            password_hash,
            locked_until,
        }))
    }

    pub(crate) async fn mark_login_success(
        pool: &PgPool,
        member_id: Uuid,
    ) -> Result<Member, sqlx::Error> {
        sqlx::query_as::<_, Member>(
            r#"
            UPDATE members
            SET failed_logins = 0, locked_until = NULL, last_login = NOW()
            WHERE id = $1
            RETURNING id, name, role, active, created_at, last_login
            "#,
        )
        .bind(member_id)
        .fetch_one(pool)
        .await
    }

    pub(crate) async fn set_password_hash(
        pool: &PgPool,
        member_id: Uuid,
        password_hash: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            UPDATE members
            SET password_hash = $2,
                failed_logins = 0,
                locked_until = NULL,
                setup_token_hash = NULL,
                setup_expires_at = NULL
            WHERE id = $1
            "#,
        )
        .bind(member_id)
        .bind(password_hash)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn store_setup_token(
        pool: &PgPool,
        member_id: Uuid,
        token_hash: &str,
    ) -> Result<bool, sqlx::Error> {
        let updated = sqlx::query(
            r#"
            UPDATE members
            SET setup_token_hash = $2,
                setup_expires_at = NOW() + INTERVAL '48 hours',
                password_hash = NULL
            WHERE id = $1 AND active = TRUE
            "#,
        )
        .bind(member_id)
        .bind(token_hash)
        .execute(pool)
        .await?;
        Ok(updated.rows_affected() == 1)
    }

    pub(crate) async fn member_name_for_setup_token(
        pool: &PgPool,
        token_hash: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar(
            r#"
            SELECT name FROM members
            WHERE setup_token_hash = $1
              AND setup_expires_at > NOW()
              AND active = TRUE
            "#,
        )
        .bind(token_hash)
        .fetch_optional(pool)
        .await
    }

    pub(crate) async fn consume_setup_token(
        pool: &PgPool,
        token_hash: &str,
        password_hash: &str,
    ) -> Result<Option<Member>, sqlx::Error> {
        sqlx::query_as::<_, Member>(
            r#"
            UPDATE members
            SET password_hash = $2,
                failed_logins = 0,
                locked_until = NULL,
                setup_token_hash = NULL,
                setup_expires_at = NULL
            WHERE setup_token_hash = $1
              AND setup_expires_at > NOW()
              AND active = TRUE
            RETURNING id, name, role, active, created_at, last_login
            "#,
        )
        .bind(token_hash)
        .bind(password_hash)
        .fetch_optional(pool)
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::password::verify_password;
    use crate::models::MemberRole;

    async fn password_hash(pool: &PgPool, name: &str) -> Option<String> {
        sqlx::query_scalar("SELECT password_hash FROM members WHERE lower(name) = lower($1)")
            .bind(name)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn bootstrap_admin_applies_once_and_rejects_a_taken_name(pool: PgPool) {
        Member::create(&pool, "Taken", MemberRole::Member)
            .await
            .unwrap();
        let error = Member::bootstrap_admin(&pool, "Taken", "long-password")
            .await
            .unwrap_err();
        assert!(matches!(error, BootstrapError::DuplicateName));
        assert!(password_hash(&pool, "Admin").await.is_none());

        assert!(matches!(
            Member::bootstrap_admin(&pool, " \n ", "long-password").await,
            Err(BootstrapError::InvalidName)
        ));
        assert!(matches!(
            Member::bootstrap_admin(&pool, "Chief", "short").await,
            Err(BootstrapError::PasswordLength)
        ));

        assert_eq!(
            Member::bootstrap_admin(&pool, "Chief", "long-password")
                .await
                .unwrap(),
            BootstrapStatus::Applied
        );
        let hash = password_hash(&pool, "Chief").await.expect("password set");
        assert!(verify_password("long-password", &hash));

        assert_eq!(
            Member::bootstrap_admin(&pool, "Someone Else", "another-password")
                .await
                .unwrap(),
            BootstrapStatus::AlreadyConfigured
        );
        assert!(password_hash(&pool, "Chief").await.is_some());
        assert!(
            Member::find_active_by_name(&pool, "Someone Else")
                .await
                .unwrap()
                .is_none()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn login_attempts_lock_from_the_fifth_failure(pool: PgPool) {
        let name = format!("Delay {}", Uuid::new_v4());
        let member = Member::create(&pool, &name, MemberRole::Member)
            .await
            .unwrap();

        for expected in 1..=4 {
            let record = Member::begin_login_attempt(&pool, &name)
                .await
                .unwrap()
                .expect("attempt");
            assert_eq!(record.id, member.id);
            assert!(record.locked_until.is_none());
            let count: i32 = sqlx::query_scalar("SELECT failed_logins FROM members WHERE id = $1")
                .bind(member.id)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, expected);
        }

        let fifth = Member::begin_login_attempt(&pool, &name)
            .await
            .unwrap()
            .expect("fifth attempt");
        let wait = (fifth.locked_until.expect("lock") - Utc::now()).num_seconds();
        assert!((0..=2).contains(&wait), "first lock was {wait}s");
        assert!(
            Member::begin_login_attempt(&pool, &name)
                .await
                .unwrap()
                .is_none(),
            "a lock in progress rejects further attempts"
        );

        for _ in 0..9 {
            sqlx::query(
                "UPDATE members SET locked_until = NOW() - INTERVAL '1 second' WHERE id = $1",
            )
            .bind(member.id)
            .execute(&pool)
            .await
            .unwrap();
            Member::begin_login_attempt(&pool, &name)
                .await
                .unwrap()
                .expect("attempt after lock");
        }
        let (count, locked_until): (i32, DateTime<Utc>) =
            sqlx::query_as("SELECT failed_logins, locked_until FROM members WHERE id = $1")
                .bind(member.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 14);
        let capped = (locked_until - Utc::now()).num_seconds();
        assert!((290..=300).contains(&capped), "cap was {capped}s");

        Member::mark_login_success(&pool, member.id).await.unwrap();
        let (count, locked_until): (i32, Option<DateTime<Utc>>) =
            sqlx::query_as("SELECT failed_logins, locked_until FROM members WHERE id = $1")
                .bind(member.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
        assert!(locked_until.is_none());
    }
}
