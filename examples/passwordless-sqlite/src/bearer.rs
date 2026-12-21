//! Session bearer secrets, their digests and small conversions.

use crate::{SessionBearer, StorageError};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn new_bearer() -> Result<SessionBearer, StorageError> {
    Ok(SessionBearer {
        token: random_hex()?,
        csrf: random_hex()?,
    })
}

pub(crate) fn random_hex() -> Result<String, StorageError> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| StorageError::Random)?;
    Ok(hex(&bytes))
}

/// SHA-256 of a session token: the only form of the token that is stored.
pub(crate) fn session_digest(token: &[u8]) -> [u8; 32] {
    Sha256::digest(token).into()
}

pub(crate) fn now_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|value| i64::try_from(value.as_secs()).ok())
        .unwrap_or(i64::MAX)
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

pub(crate) fn decode_hex(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 {
        return None;
    }
    let mut result = [0_u8; 32];
    for (output, [high, low]) in result.iter_mut().zip(value.as_bytes().as_chunks::<2>().0) {
        *output = (nibble(*high)? << 4) | nibble(*low)?;
    }
    Some(result)
}

fn nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        _ => None,
    }
}
