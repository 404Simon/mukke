use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use crate::app::AppState;
use crate::error::ApiError;

const PIN_LENGTH: usize = 12;

pub fn pin_lookup(secret: &[u8], pin: &str) -> Vec<u8> {
    hmac_sha256(secret, pin.as_bytes())
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    const BLOCK: usize = 64;
    let mut block_key = [0u8; BLOCK];
    let digest;
    let key = if key.len() > BLOCK {
        digest = Sha256::digest(key);
        digest.as_slice()
    } else {
        key
    };
    for (slot, byte) in block_key.iter_mut().zip(key) {
        *slot = *byte;
    }
    let mut inner = Sha256::new();
    for byte in &block_key {
        inner.update([byte ^ 0x36]);
    }
    inner.update(data);
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    for byte in &block_key {
        outer.update([byte ^ 0x5c]);
    }
    outer.update(inner);
    outer.finalize().to_vec()
}

pub async fn pin_secret(state: &AppState) -> Result<Vec<u8>, ApiError> {
    let mut writer = state.db.writer.lock().await;
    let existing = sqlx::query_scalar!("SELECT value FROM settings WHERE key = 'pin_secret'")
        .fetch_optional(&mut *writer)
        .await?;
    if let Some(value) = existing {
        return URL_SAFE_NO_PAD
            .decode(value)
            .map_err(|error| ApiError::internal(format!("pin secret: {error}")));
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|error| ApiError::internal(format!("system randomness: {error}")))?;
    let value = URL_SAFE_NO_PAD.encode(bytes);
    sqlx::query!(
        "INSERT INTO settings (key, value) VALUES ('pin_secret', ?)",
        value
    )
    .execute(&mut *writer)
    .await?;
    Ok(bytes.to_vec())
}

pub fn generate_pin() -> Result<String, ApiError> {
    let mut pin = String::with_capacity(PIN_LENGTH);
    let mut byte = [0u8; 1];
    for _ in 0..PIN_LENGTH {
        loop {
            getrandom::fill(&mut byte)
                .map_err(|error| ApiError::internal(format!("system randomness: {error}")))?;
            if byte[0] < 250 {
                pin.push(char::from(b'0' + byte[0] % 10));
                break;
            }
        }
    }
    Ok(pin)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    #[test]
    fn hmac_matches_rfc4231_case_one() {
        let key = [0x0b_u8; 20];
        let digest = hmac_sha256(&key, b"Hi There");
        let mut hex = String::new();
        for byte in digest {
            write!(&mut hex, "{byte:02x}").expect("write");
        }
        assert_eq!(
            hex,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }
}
