//! Argon2id password hashing. Hashing runs off the async runtime.

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use rand::rngs::OsRng;
use std::sync::OnceLock;
use tokio::sync::Semaphore;

const MAX_CONCURRENT_HASHES: usize = 4;

fn hash_slots() -> &'static Semaphore {
    static SLOTS: OnceLock<Semaphore> = OnceLock::new();
    SLOTS.get_or_init(|| Semaphore::new(MAX_CONCURRENT_HASHES))
}

pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let mut rng = OsRng;
    let salt = SaltString::generate(&mut rng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

pub fn verify_password(password: &str, encoded: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| hash_password("dummy-password-not-used-for-login").expect("dummy hash"))
}

pub fn warm_dummy_hash() {
    let _ = dummy_hash();
}

async fn run_hash_job<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ()> {
    let permit = hash_slots().acquire().await.map_err(|_| ())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job()
    })
    .await
    .map_err(|_| ())
}

/// Verifies `password` against `hash`, or against a dummy hash when `hash` is missing.
/// Always performs one Argon2 verification so missing names are not faster.
pub async fn check_password(password: String, hash: Option<String>) -> Result<bool, ()> {
    run_hash_job(move || {
        let fallback = dummy_hash().to_string();
        verify_password(&password, hash.as_deref().unwrap_or(&fallback))
    })
    .await
}

pub async fn hash_password_async(password: String) -> Result<String, ()> {
    run_hash_job(move || hash_password(&password))
        .await?
        .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_round_trip_rejects_a_different_password() {
        let hash = hash_password("correct-horse").unwrap();
        assert!(verify_password("correct-horse", &hash));
        assert!(!verify_password("wrong-horse", &hash));
        assert!(!verify_password("correct-horse", "not-a-hash"));
    }
}
