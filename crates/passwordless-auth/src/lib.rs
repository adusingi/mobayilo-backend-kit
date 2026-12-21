//! Pure passwordless challenge issuance and transition proposals.
//!
//! This crate generates a six-digit code and an independent 256-bit link token,
//! while retaining only purpose-bound keyed digests in [`ChallengeRecord`].
//! [`evaluate`] never authenticates a browser or creates a reusable grant: its
//! successful result is only a compare-and-swap proposal for a host-owned durable
//! transaction. See the workspace SQLite reference for that transaction.

use ring::hkdf;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use std::time::Duration;
use subtle::ConstantTimeEq;

/// The default challenge lifetime: ten minutes.
pub const DEFAULT_LIFETIME: Duration = Duration::from_secs(10 * 60);
/// The default number of failed proof attempts allowed.
pub const DEFAULT_ATTEMPTS: u32 = 12;
/// A keyed SHA-256 proof digest stored by the host.
pub type ProofDigest = [u8; 32];

const MASTER_BYTES: usize = 32;
const TOKEN_BYTES: usize = 32;
const TOKEN_HEX: usize = TOKEN_BYTES * 2;
const KEY_SALT: &[u8] = b"mobayilo.passwordless-auth.v1";
const CODE_KEY_INFO: &[u8] = b"email-code-proof";
const LINK_KEY_INFO: &[u8] = b"email-link-proof";
const DIGEST_DOMAIN: &[u8] = b"passwordless-auth/challenge/v1\0";

/// Errors from configuration or operating-system randomness. No variant carries
/// a generated secret or key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidKey,
    InvalidPolicy,
    InvalidScope,
    Random,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidKey => "passwordless key must contain exactly 32 bytes",
            Self::InvalidPolicy => "passwordless challenge policy is invalid",
            Self::InvalidScope => "passwordless challenge scope is invalid",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for Error {}

/// App-owned keys, deliberately without `Debug`, `Display`, or serialization.
/// Different applications must configure different master keys.
pub struct ChallengeKeys {
    code: hmac::Key,
    link: hmac::Key,
}

impl ChallengeKeys {
    /// Derives independent code and link keys from one app-owned 256-bit key.
    pub fn new(master: &[u8]) -> Result<Self, Error> {
        if master.len() != MASTER_BYTES {
            return Err(Error::InvalidKey);
        }
        let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, KEY_SALT).extract(master);
        Ok(Self {
            code: derive_hmac(&prk, CODE_KEY_INFO)?,
            link: derive_hmac(&prk, LINK_KEY_INFO)?,
        })
    }
}

fn derive_hmac(prk: &hkdf::Prk, info: &'static [u8]) -> Result<hmac::Key, Error> {
    let infos = [info];
    let okm = prk
        .expand(&infos, hmac::HMAC_SHA256)
        .map_err(|_| Error::InvalidKey)?;
    Ok(hmac::Key::from(okm))
}

/// Expiry and failed-attempt policy copied into each durable record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChallengePolicy {
    lifetime: Duration,
    attempts: u32,
}

impl ChallengePolicy {
    pub fn new(lifetime: Duration, attempts: u32) -> Result<Self, Error> {
        if lifetime.as_secs() == 0 || lifetime.as_secs() > i64::MAX as u64 || attempts == 0 {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self { lifetime, attempts })
    }

    pub fn lifetime(self) -> Duration {
        self.lifetime
    }

    pub fn attempts(self) -> u32 {
        self.attempts
    }
}

impl Default for ChallengePolicy {
    fn default() -> Self {
        Self {
            lifetime: DEFAULT_LIFETIME,
            attempts: DEFAULT_ATTEMPTS,
        }
    }
}

/// The complete persistable challenge row. It intentionally has no `Debug`:
/// keyed digests should not be copied into ordinary logs.
pub struct ChallengeRecord {
    app: String,
    principal: String,
    purpose: String,
    identifier: String,
    revision: u64,
    code_digest: ProofDigest,
    link_digest: ProofDigest,
    expires_at: i64,
    attempts: u32,
    attempt_limit: u32,
    consumed_at: Option<i64>,
}

impl ChallengeRecord {
    /// Restores a row loaded from durable storage. Invalid or inconsistent rows
    /// are rejected rather than becoming usable proof records.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        app: String,
        principal: String,
        purpose: String,
        identifier: String,
        revision: u64,
        code_digest: ProofDigest,
        link_digest: ProofDigest,
        expires_at: i64,
        attempts: u32,
        attempt_limit: u32,
        consumed_at: Option<i64>,
    ) -> Result<Self, Error> {
        validate_scope(&app)?;
        validate_scope(&principal)?;
        validate_scope(&purpose)?;
        if !valid_identifier(&identifier)
            || attempt_limit == 0
            || attempts > attempt_limit
            || expires_at <= 0
        {
            return Err(Error::InvalidScope);
        }
        Ok(Self {
            app,
            principal,
            purpose,
            identifier,
            revision,
            code_digest,
            link_digest,
            expires_at,
            attempts,
            attempt_limit,
            consumed_at,
        })
    }

    pub fn app(&self) -> &str {
        &self.app
    }

    pub fn principal(&self) -> &str {
        &self.principal
    }

    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn code_digest(&self) -> &ProofDigest {
        &self.code_digest
    }

    pub fn link_digest(&self) -> &ProofDigest {
        &self.link_digest
    }

    pub fn expires_at(&self) -> i64 {
        self.expires_at
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    pub fn attempt_limit(&self) -> u32 {
        self.attempt_limit
    }

    pub fn consumed_at(&self) -> Option<i64> {
        self.consumed_at
    }
}

/// Code and link delivered to the same recipient. Deliberately without
/// `Debug`, `Display`, `Clone`, or serialization.
pub struct DeliverySecrets {
    code: String,
    link: String,
}

impl DeliverySecrets {
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn link_token(&self) -> &str {
        &self.link
    }
}

/// Creates one common challenge row and its two alternative delivery proofs.
/// `now` and the stored expiry are Unix seconds supplied by the host.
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
    let lifetime = i64::try_from(policy.lifetime.as_secs()).map_err(|_| Error::InvalidPolicy)?;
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
            attempt_limit: policy.attempts,
            consumed_at: None,
        },
        DeliverySecrets { code, link },
    ))
}

/// A proof presented to the common challenge row.
#[derive(Clone, Copy)]
pub enum Proof<'a> {
    Code(&'a str),
    Link(&'a str),
}

/// Why no durable mutation may authorize this evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    ScopeMismatch,
    Consumed,
    Expired,
    AttemptsExhausted,
}

/// A successful comparison proposal. This is not an authenticated identity,
/// authorization, session, or reusable grant. A host may use it only as the
/// expected values of one atomic durable consume-and-rotate transaction.
pub struct ConsumeProposal {
    expected_revision: u64,
    next_revision: u64,
    consumed_at: i64,
}

impl ConsumeProposal {
    pub fn expected_revision(&self) -> u64 {
        self.expected_revision
    }

    pub fn next_revision(&self) -> u64 {
        self.next_revision
    }

    pub fn consumed_at(&self) -> i64 {
        self.consumed_at
    }
}

/// The result of pure proof evaluation.
pub enum Transition {
    /// A wrong or malformed proof consumes one attempt and revision if its CAS
    /// predicates still match when durably applied.
    Invalid {
        expected_revision: u64,
        next_revision: u64,
        next_attempts: u32,
    },
    /// A comparison succeeded; authorization still requires the host transaction.
    Proven(ConsumeProposal),
    /// No mutation is proposed.
    Refused(Refusal),
}

/// Purely evaluates a proof against one exact app/purpose/identifier row.
pub fn evaluate(
    keys: &ChallengeKeys,
    record: &ChallengeRecord,
    app: &str,
    purpose: &str,
    identifier: &str,
    proof: Proof<'_>,
    now: i64,
) -> Transition {
    if record.app != app || record.purpose != purpose || record.identifier != identifier {
        return Transition::Refused(Refusal::ScopeMismatch);
    }
    if record.consumed_at.is_some() {
        return Transition::Refused(Refusal::Consumed);
    }
    if now >= record.expires_at {
        return Transition::Refused(Refusal::Expired);
    }
    if record.attempts >= record.attempt_limit {
        return Transition::Refused(Refusal::AttemptsExhausted);
    }
    let matches = match proof {
        Proof::Code(presented) => normalize_code(presented).is_some_and(|code| {
            digest_matches(
                &record.code_digest,
                &proof_digest(
                    &keys.code,
                    &record.app,
                    &record.purpose,
                    &record.principal,
                    &record.identifier,
                    code.as_bytes(),
                ),
            )
        }),
        Proof::Link(presented) => normalize_link(presented).is_some_and(|link| {
            digest_matches(
                &record.link_digest,
                &proof_digest(
                    &keys.link,
                    &record.app,
                    &record.purpose,
                    &record.principal,
                    &record.identifier,
                    link.as_bytes(),
                ),
            )
        }),
    };
    let Some(next_revision) = record.revision.checked_add(1) else {
        return Transition::Refused(Refusal::AttemptsExhausted);
    };
    if matches {
        Transition::Proven(ConsumeProposal {
            expected_revision: record.revision,
            next_revision,
            consumed_at: now,
        })
    } else {
        Transition::Invalid {
            expected_revision: record.revision,
            next_revision,
            next_attempts: record.attempts + 1,
        }
    }
}

fn validate_scope(value: &str) -> Result<(), Error> {
    let valid = (1..=255).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != 0);
    valid.then_some(()).ok_or(Error::InvalidScope)
}

fn normalize_code(value: &str) -> Option<&str> {
    let value = value.trim();
    (value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_digit())).then_some(value)
}

fn normalize_link(value: &str) -> Option<&str> {
    (value.len() == TOKEN_HEX
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then_some(value)
}

fn proof_digest(
    key: &hmac::Key,
    app: &str,
    purpose: &str,
    principal: &str,
    identifier: &str,
    secret: &[u8],
) -> ProofDigest {
    let mut context = hmac::Context::with_key(key);
    context.update(DIGEST_DOMAIN);
    for value in [
        app.as_bytes(),
        purpose.as_bytes(),
        principal.as_bytes(),
        identifier.as_bytes(),
    ] {
        context.update(&(value.len() as u64).to_be_bytes());
        context.update(value);
    }
    context.update(secret);
    let mut digest = [0_u8; 32];
    digest.copy_from_slice(context.sign().as_ref());
    digest
}

fn digest_matches(stored: &ProofDigest, computed: &ProofDigest) -> bool {
    bool::from(stored.ct_eq(computed))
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

fn valid_identifier(value: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(byte: u8) -> ChallengeKeys {
        ChallengeKeys::new(&[byte; 32]).unwrap()
    }

    #[test]
    fn defaults_issue_six_digits_and_a_256_bit_link() {
        let (record, secrets) = issue(
            &keys(7),
            ChallengePolicy::default(),
            "app-a",
            "user-1",
            "sign-in",
            1_000,
        )
        .unwrap();
        assert_eq!(secrets.code().len(), 6);
        assert!(secrets.code().bytes().all(|byte| byte.is_ascii_digit()));
        assert_eq!(secrets.link_token().len(), 64);
        assert_eq!(record.expires_at(), 1_600);
        assert_eq!(record.attempt_limit(), 12);
    }

    #[test]
    fn code_and_link_are_alternative_proofs_of_one_row() {
        let key = keys(8);
        let (record, secrets) = issue(
            &key,
            ChallengePolicy::default(),
            "app-a",
            "user-1",
            "sign-in",
            1_000,
        )
        .unwrap();
        for proof in [
            Proof::Code(secrets.code()),
            Proof::Link(secrets.link_token()),
        ] {
            assert!(matches!(
                evaluate(
                    &key,
                    &record,
                    "app-a",
                    "sign-in",
                    record.identifier(),
                    proof,
                    1_001
                ),
                Transition::Proven(_)
            ));
        }
    }

    #[test]
    fn malformed_expired_exhausted_and_consumed_records_refuse() {
        let key = keys(9);
        let (record, secrets) = issue(
            &key,
            ChallengePolicy::new(Duration::from_secs(1), 1).unwrap(),
            "app-a",
            "user-1",
            "sign-in",
            1_000,
        )
        .unwrap();
        assert!(matches!(
            evaluate(
                &key,
                &record,
                "app-a",
                "sign-in",
                record.identifier(),
                Proof::Code("123"),
                1_000
            ),
            Transition::Invalid {
                next_attempts: 1,
                ..
            }
        ));
        assert!(matches!(
            evaluate(
                &key,
                &record,
                "app-a",
                "sign-in",
                record.identifier(),
                Proof::Code(secrets.code()),
                1_001
            ),
            Transition::Refused(Refusal::Expired)
        ));
        let exhausted = ChallengeRecord::restore(
            record.app.clone(),
            record.principal.clone(),
            record.purpose.clone(),
            record.identifier.clone(),
            1,
            record.code_digest,
            record.link_digest,
            record.expires_at,
            1,
            1,
            None,
        )
        .unwrap();
        assert!(matches!(
            evaluate(
                &key,
                &exhausted,
                "app-a",
                "sign-in",
                exhausted.identifier(),
                Proof::Code(secrets.code()),
                1_000
            ),
            Transition::Refused(Refusal::AttemptsExhausted)
        ));
        let consumed = ChallengeRecord::restore(
            record.app.clone(),
            record.principal.clone(),
            record.purpose.clone(),
            record.identifier.clone(),
            1,
            record.code_digest,
            record.link_digest,
            record.expires_at,
            0,
            1,
            Some(1_000),
        )
        .unwrap();
        assert!(matches!(
            evaluate(
                &key,
                &consumed,
                "app-a",
                "sign-in",
                consumed.identifier(),
                Proof::Link(secrets.link_token()),
                1_000
            ),
            Transition::Refused(Refusal::Consumed)
        ));
    }

    #[test]
    fn app_purpose_and_key_are_isolated_and_leading_zero_is_preserved() {
        let key = keys(10);
        let other_key = keys(11);
        let id = "12345678-1234-4234-8234-123456789abc".to_owned();
        let code = "012345";
        let record = ChallengeRecord::restore(
            "app-a".into(),
            "user-1".into(),
            "sign-in".into(),
            id.clone(),
            0,
            proof_digest(
                &key.code,
                "app-a",
                "sign-in",
                "user-1",
                &id,
                code.as_bytes(),
            ),
            [0; 32],
            2_000,
            0,
            12,
            None,
        )
        .unwrap();
        assert!(matches!(
            evaluate(
                &key,
                &record,
                "app-a",
                "sign-in",
                &id,
                Proof::Code(" 012345\n"),
                1_000
            ),
            Transition::Proven(_)
        ));
        assert!(matches!(
            evaluate(
                &key,
                &record,
                "app-b",
                "sign-in",
                &id,
                Proof::Code(code),
                1_000
            ),
            Transition::Refused(Refusal::ScopeMismatch)
        ));
        assert!(matches!(
            evaluate(
                &key,
                &record,
                "app-a",
                "reset",
                &id,
                Proof::Code(code),
                1_000
            ),
            Transition::Refused(Refusal::ScopeMismatch)
        ));
        assert!(matches!(
            evaluate(
                &other_key,
                &record,
                "app-a",
                "sign-in",
                &id,
                Proof::Code(code),
                1_000
            ),
            Transition::Invalid { .. }
        ));
    }
}
