//! Challenge issuance: random code, link token and identifier.

use crate::keys::proof_digest;
use crate::random::{generate_code, generate_identifier, generate_secret_hex};
use crate::{ChallengeKeys, ChallengePolicy, ChallengeRecord, Error};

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
