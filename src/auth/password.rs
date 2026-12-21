//! Argon2id password hashing. Hashing runs off the async runtime.

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use rand::rngs::OsRng;
use std::sync::OnceLock;

pub const MIN_PASSWORD_CHARS: usize = 10;
pub const MAX_PASSWORD_CHARS: usize = 128;

pub fn password_length_ok(password: &str) -> bool {
    let length = password.chars().count();
    (MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&length)
}

/// Delay after `previous_failures` wrong passwords: 1s, 2s, 4s, … capped at 5 minutes.
pub fn login_backoff_seconds(previous_failures: i32) -> i64 {
    let exponent = previous_failures.clamp(0, 9) as u32;
    (1i64 << exponent).min(5 * 60)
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

/// Verifies `password` against `hash`, or against a dummy hash when `hash` is missing.
/// Always performs one Argon2 verification so missing names are not faster.
pub async fn check_password(password: String, hash: Option<String>) -> Result<bool, ()> {
    tokio::task::spawn_blocking(move || {
        let fallback = dummy_hash().to_string();
        verify_password(&password, hash.as_deref().unwrap_or(&fallback))
    })
    .await
    .map_err(|_| ())
}

pub async fn hash_password_async(password: String) -> Result<String, ()> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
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
    fn backoff_starts_at_one_second_and_caps_at_five_minutes() {
        assert_eq!(login_backoff_seconds(0), 1);
        assert_eq!(login_backoff_seconds(1), 2);
        assert_eq!(login_backoff_seconds(2), 4);
        assert_eq!(login_backoff_seconds(8), 256);
        assert_eq!(login_backoff_seconds(9), 300);
        assert_eq!(login_backoff_seconds(20), 300);
    }

    #[test]
    fn hash_round_trip_rejects_a_different_password() {
        let hash = hash_password("correct-horse").unwrap();
        assert!(verify_password("correct-horse", &hash));
        assert!(!verify_password("wrong-horse", &hash));
        assert!(!verify_password("correct-horse", "not-a-hash"));
    }
}
