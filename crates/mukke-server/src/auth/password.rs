use std::sync::OnceLock;

use anyhow::Context;
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use tokio::sync::Semaphore;

pub const MIN_PASSWORD_LENGTH: usize = 10;

static HASH_SLOTS: Semaphore = Semaphore::const_new(4);

pub fn check_password_policy(password: &str) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD_LENGTH {
        Err(format!(
            "Password must be at least {MIN_PASSWORD_LENGTH} characters"
        ))
    } else {
        Ok(())
    }
}

pub async fn hash_password(password: &str) -> anyhow::Result<String> {
    let password = password.to_owned();
    in_hash_slot(move || hash_blocking(&password)).await
}

async fn in_hash_slot<T: Send + 'static>(
    task: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    let slot = HASH_SLOTS.acquire().await.context("password slot")?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        task()
    })
    .await
    .context("password task")?
}

fn hash_blocking(password: &str) -> anyhow::Result<String> {
    let mut salt_bytes = [0u8; 16];
    getrandom::fill(&mut salt_bytes).context("system randomness")?;
    let salt =
        SaltString::encode_b64(&salt_bytes).map_err(|error| anyhow::anyhow!("salt: {error}"))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| anyhow::anyhow!("hash password: {error}"))
}

pub async fn verify_password(password: &str, hash: &str) -> anyhow::Result<bool> {
    let password = password.to_owned();
    let hash = hash.to_owned();
    in_hash_slot(move || verify_blocking(&password, &hash)).await
}

fn verify_blocking(password: &str, hash: &str) -> anyhow::Result<bool> {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return Ok(false);
    };
    match Argon2::default().verify_password(password.as_bytes(), &parsed) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(error) => Err(anyhow::anyhow!("verify password: {error}")),
    }
}

pub async fn verify_missing(password: &str) -> anyhow::Result<()> {
    let hash = dummy_hash().await?;
    let _ = verify_password(password, &hash).await?;
    Ok(())
}

pub async fn dummy_hash() -> anyhow::Result<String> {
    static DUMMY: OnceLock<String> = OnceLock::new();
    if let Some(hash) = DUMMY.get() {
        return Ok(hash.clone());
    }
    let hash = hash_password("mukke-dummy-password").await?;
    let _ = DUMMY.set(hash.clone());
    Ok(hash)
}
