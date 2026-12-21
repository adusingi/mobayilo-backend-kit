//! Challenge issuance: random code, link token and identifier.

use crate::keys::proof_digest;
use crate::{ChallengeKeys, ChallengePolicy, ChallengeRecord, Error};
use ring::rand::{SecureRandom, SystemRandom};

const TOKEN_BYTES: usize = 32;
/// Length of the link token in lowercase hexadecimal.
pub(crate) const TOKEN_HEX: usize = TOKEN_BYTES * 2;

/// Code and link delivered to the same recipient. Deliberately without
/// `Debug`, `Display`, `Clone`, or serialization.
pub struct DeliverySecrets {
    code: String,
    link: String,
}

impl DeliverySecrets {
    /// The six-digit code, uniform over `000000` to `999999`; leading zeros
    /// are part of it.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The link token: 32 random bytes as 64 lowercase hexadecimal characters.
    pub fn link_token(&self) -> &str {
        &self.link
    }
}

/// Creates one common challenge row and its two alternative delivery proofs.
/// `now` and the stored expiry are Unix seconds supplied by the host.
///
/// The record holds only keyed digests of the code and link; the secrets are
/// returned once, for delivery, and are not kept.
pub fn issue(
    keys: &ChallengeKeys,
    policy: ChallengePolicy,
    app: &str,
    principal: &str,
    purpose: &str,
    now: i64,
) -> Result<(ChallengeRecord, DeliverySecrets), Error> {
    validate_scope(app)?;
    validate_scope(principal)?;
    validate_scope(purpose)?;
    if now < 0 {
        return Err(Error::InvalidPolicy);
    }
    let lifetime = i64::try_from(policy.lifetime().as_secs()).map_err(|_| Error::InvalidPolicy)?;
    let expires_at = now.checked_add(lifetime).ok_or(Error::InvalidPolicy)?;
    let identifier = generate_identifier()?;
    let code = generate_code()?;
    let link = generate_secret_hex()?;
    let code_digest = proof_digest(
        &keys.code,
        app,
        purpose,
        principal,
        &identifier,
        code.as_bytes(),
    );
    let link_digest = proof_digest(
        &keys.link,
        app,
        purpose,
        principal,
        &identifier,
        link.as_bytes(),
    );
    Ok((
        ChallengeRecord {
            app: app.to_owned(),
            principal: principal.to_owned(),
            purpose: purpose.to_owned(),
            identifier,
            revision: 0,
            code_digest,
            link_digest,
            expires_at,
            attempts: 0,
            attempt_limit: policy.attempts(),
            consumed_at: None,
        },
        DeliverySecrets { code, link },
    ))
}

pub(crate) fn validate_scope(value: &str) -> Result<(), Error> {
    let valid = (1..=255).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != 0);
    valid.then_some(()).ok_or(Error::InvalidScope)
}

fn generate_code() -> Result<String, Error> {
    const LIMIT: u32 = 4_294_000_000;
    for _ in 0..64 {
        let mut bytes = [0_u8; 4];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| Error::Random)?;
        let value = u32::from_be_bytes(bytes);
        if value < LIMIT {
            return Ok(format!("{:06}", value % 1_000_000));
        }
    }
    Err(Error::Random)
}

fn generate_secret_hex() -> Result<String, Error> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Error::Random)?;
    Ok(hex(&bytes))
}

fn generate_identifier() -> Result<String, Error> {
    let mut bytes = [0_u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Error::Random)?;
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
