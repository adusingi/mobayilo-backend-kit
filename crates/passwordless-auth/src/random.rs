//! Secret generation from the platform random source (`getrandom`).
//!
//! On Cloudflare Workers the source is `crypto.getRandomValues`.

use crate::Error;

/// Bytes in the link token: 256 bits.
pub(crate) const TOKEN_BYTES: usize = 32;
/// Length of the link token in lowercase hexadecimal.
pub(crate) const TOKEN_HEX: usize = TOKEN_BYTES * 2;
/// The largest multiple of 1 000 000 that fits in `u32`. A sample at or above
/// it is rejected, so every code from `000000` to `999999` has the same
/// probability (no modulo bias).
const CODE_SAMPLE_LIMIT: u32 = (u32::MAX / 1_000_000) * 1_000_000;
/// Rejection happens with probability below 0.03 %, so 64 draws that all fail
/// mean a broken random source, not bad luck.
const CODE_DRAWS: usize = 64;

fn fill(bytes: &mut [u8]) -> Result<(), Error> {
    getrandom::fill(bytes).map_err(|_| Error::Random)
}

/// Maps one uniform 32-bit sample to a six-digit code, or `None` when the
/// sample must be rejected.
pub(crate) fn code_from_sample(sample: u32) -> Option<String> {
    (sample < CODE_SAMPLE_LIMIT).then(|| format!("{:06}", sample % 1_000_000))
}

/// A uniform six-digit code; leading zeros are kept.
pub(crate) fn generate_code() -> Result<String, Error> {
    for _ in 0..CODE_DRAWS {
        let mut bytes = [0_u8; 4];
        fill(&mut bytes)?;
        if let Some(code) = code_from_sample(u32::from_be_bytes(bytes)) {
            return Ok(code);
        }
    }
    Err(Error::Random)
}

/// A 256-bit link token as 64 lowercase hexadecimal characters.
pub(crate) fn generate_secret_hex() -> Result<String, Error> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    fill(&mut bytes)?;
    Ok(hex(&bytes))
}

/// Reservation markers stay below 2^53, so a JavaScript number (a D1 binding
/// on a Worker) holds them exactly.
pub(crate) const MARKER_LIMIT: i64 = 1 << 53;

/// A random 53-bit marker for one reservation: it proves that a returned row
/// is the one that this reservation wrote.
pub(crate) fn generate_marker() -> Result<i64, Error> {
    let mut bytes = [0_u8; 8];
    fill(&mut bytes)?;
    Ok(i64::from_be_bytes(bytes) & (MARKER_LIMIT - 1))
}

/// A random lowercase UUID version 4.
pub(crate) fn generate_identifier() -> Result<String, Error> {
    let mut bytes = [0_u8; 16];
    fill(&mut bytes)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let text = hex(&bytes);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &text[..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..]
    ))
}

/// Whether `value` has the exact form that [`generate_identifier`] makes.
pub(crate) fn valid_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => *byte == b'-',
            14 => *byte == b'4',
            19 => matches!(byte, b'8' | b'9' | b'a' | b'b'),
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(byte),
        })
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
