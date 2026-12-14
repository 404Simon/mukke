use axum::http::header::{ACCEPT_ENCODING, HeaderMap};

use crate::error::ApiError;

pub fn parse_hash(value: &str) -> Result<[u8; 32], ApiError> {
    let bytes = value.as_bytes();
    if bytes.len() != 64 {
        return Err(ApiError::bad_request("Invalid content hash"));
    }
    let mut hash = [0u8; 32];
    for (index, byte) in hash.iter_mut().enumerate() {
        let high = hex_digit(bytes[index * 2]).ok_or_else(invalid_hash)?;
        let low = hex_digit(bytes[index * 2 + 1]).ok_or_else(invalid_hash)?;
        *byte = (high << 4) | low;
    }
    Ok(hash)
}

fn invalid_hash() -> ApiError {
    ApiError::bad_request("Invalid content hash")
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn validate_key(key: &str) -> Result<(), ApiError> {
    if key.chars().count() > 200 {
        return Err(ApiError::bad_request("Analysis key too long"));
    }
    let version = key
        .strip_prefix("eternal-core@")
        .ok_or_else(|| ApiError::bad_request("Invalid analysis key"))?;
    let (version, options) = version
        .split_once(';')
        .ok_or_else(|| ApiError::bad_request("Invalid analysis key"))?;
    if options.trim().is_empty() || !valid_semver(version) {
        return Err(ApiError::bad_request("Invalid analysis key"));
    }
    Ok(())
}

fn valid_semver(version: &str) -> bool {
    let (main, build) = match version.split_once('+') {
        Some((main, build)) => (main, Some(build)),
        None => (version, None),
    };
    let (main, prerelease) = match main.split_once('-') {
        Some((main, prerelease)) => (main, Some(prerelease)),
        None => (main, None),
    };
    let parts: Vec<&str> = main.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|part| valid_numeric(part, false)) {
        return false;
    }
    if let Some(prerelease) = prerelease
        && !valid_identifiers(prerelease, true)
    {
        return false;
    }
    if let Some(build) = build
        && !valid_identifiers(build, false)
    {
        return false;
    }
    true
}

fn valid_numeric(value: &str, allow_leading_zero: bool) -> bool {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    allow_leading_zero || value.len() == 1 || !value.starts_with('0')
}

fn valid_identifiers(value: &str, numeric_no_leading_zero: bool) -> bool {
    value.split('.').all(|part| {
        !part.is_empty()
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && (!numeric_no_leading_zero
                || !part.bytes().all(|b| b.is_ascii_digit())
                || valid_numeric(part, false))
    })
}

pub fn accepts_zstd(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.split(',').any(|part| {
                let mut pieces = part.trim().split(';');
                let encoding = pieces.next().unwrap_or_default().trim();
                if !encoding.eq_ignore_ascii_case("zstd") {
                    return false;
                }
                !pieces.any(|piece| {
                    piece
                        .trim()
                        .strip_prefix("q=")
                        .and_then(|q| q.parse::<f64>().ok())
                        .is_some_and(|q| q <= 0.0)
                })
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_keys() {
        assert!(validate_key("eternal-core@1.2.3;t=0.5;i=4").is_ok());
        assert!(validate_key("eternal-core@0.1.0-beta.1+build;t=1").is_ok());
        assert!(validate_key("eternal-core@1.2;t=1").is_err());
        assert!(validate_key("other@1.2.3;t=1").is_err());
        assert!(validate_key("eternal-core@1.2.3;").is_err());
        assert!(validate_key(&format!("eternal-core@1.2.3;{}", "x".repeat(200))).is_err());
    }

    #[test]
    fn validates_hashes() {
        let hash = "ab".repeat(32);
        assert!(parse_hash(&hash).is_ok());
        assert!(parse_hash("xyz").is_err());
        assert!(parse_hash(&"g".repeat(64)).is_err());
    }
}
