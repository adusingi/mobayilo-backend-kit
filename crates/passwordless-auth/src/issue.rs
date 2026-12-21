//! Challenge issuance: random code, link token, identifier and the pending
//! session of the asking browser.

use crate::keys::proof_digest;
use crate::random::{generate_code, generate_identifier, generate_secret_hex};
use crate::{ChallengeKeys, ChallengePolicy, ChallengeRecord, Error, session_digest};

/// Code and link delivered to the same recipient. Deliberately without
/// `Debug`, `Display`, `Clone`, or serialization.
pub struct DeliverySecrets {
    code: Option<String>,
    link: String,
}

impl DeliverySecrets {
    /// The six-digit code, uniform over `000000` to `999999`; leading zeros
    /// are part of it. `None`: the email carries only the link (the code
    /// cap of [`crate::SendLimits`] is reached), and says so.
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    /// The link token: 32 random bytes as 64 lowercase hexadecimal characters.
    pub fn link_token(&self) -> &str {
        &self.link
    }
}

/// The pending session of the browser that asked: the code works only with
/// this token. The host sets it with [`Delivery::pending_cookie`]
/// (`__Host-` prefix, `Secure; HttpOnly; SameSite=Lax`, expires with the
/// challenge). Deliberately without `Debug`, `Display`,
/// `Clone`, or serialization; the challenge row keeps only its SHA-256.
pub struct PendingSession {
    token: String,
}

impl PendingSession {
    /// The cookie value: 32 random bytes as 64 lowercase hexadecimal
    /// characters, independent of the code and the link.
    pub fn token(&self) -> &str {
        &self.token
    }
}

/// A new challenge before the send limit decided: the row for
/// [`crate::sql::issue`], and the secrets, which only a
/// [`crate::SendDecision::Send`] releases. Deliberately without `Debug`,
/// `Clone`, or serialization.
pub struct IssuedChallenge {
    record: ChallengeRecord,
    secrets: DeliverySecrets,
    pending: PendingSession,
}

impl IssuedChallenge {
    /// The row to store with [`crate::sql::issue`].
    pub fn record(&self) -> &ChallengeRecord {
        &self.record
    }
}

/// What to send after [`crate::IssuedChallenge::decide`] said `Send`: the email
/// secrets and the pending cookie. Deliberately without `Debug` and `Clone`.
pub struct Delivery {
    record: ChallengeRecord,
    secrets: DeliverySecrets,
    pending: PendingSession,
}

impl Delivery {
    pub(crate) fn new(issued: IssuedChallenge, with_code: bool) -> Self {
        let IssuedChallenge {
            record,
            mut secrets,
            pending,
        } = issued;
        if !with_code {
            secrets.code = None;
        }
        Self {
            record,
            secrets,
            pending,
        }
    }

    /// The stored challenge (its id goes into the link).
    pub fn record(&self) -> &ChallengeRecord {
        &self.record
    }

    /// The code (if this email carries one) and the link token.
    pub fn secrets(&self) -> &DeliverySecrets {
        &self.secrets
    }

    /// The pending session of the browser that asked.
    pub fn pending(&self) -> &PendingSession {
        &self.pending
    }

    /// The `Set-Cookie` value of [`crate::PENDING_COOKIE`] for the asking
    /// browser; it expires with the challenge.
    pub fn pending_cookie(&self) -> String {
        let lifetime = self.record.expires_at - self.record.issued_at;
        crate::set_cookie(crate::PENDING_COOKIE, self.pending.token(), lifetime)
    }

    /// The three parts, for a host that keeps them apart.
    pub fn into_parts(self) -> (ChallengeRecord, DeliverySecrets, PendingSession) {
        (self.record, self.secrets, self.pending)
    }
}

/// Creates one challenge row, its two alternative delivery proofs, and the
/// pending session of the asking browser. `now` is Unix seconds (see
/// [`crate::LATEST_UNIX_SECONDS`]); it is also the time of the issue batch.
///
/// The record holds only keyed digests of the code and link and the SHA-256
/// of the pending token and of the link. The secrets are released only by
/// [`crate::IssuedChallenge::decide`], once, and are not kept.
pub fn issue(
    keys: &ChallengeKeys,
    policy: ChallengePolicy,
    app: &str,
    principal: &str,
    purpose: &str,
    now: i64,
) -> Result<IssuedChallenge, Error> {
    validate_scope(app)?;
    validate_scope(principal)?;
    validate_scope(purpose)?;
    validate_now(now)?;
    let lifetime = i64::try_from(policy.lifetime().as_secs()).map_err(|_| Error::InvalidPolicy)?;
    let expires_at = now.checked_add(lifetime).ok_or(Error::InvalidPolicy)?;
    let identifier = generate_identifier()?;
    let code = generate_code()?;
    let link = generate_secret_hex()?;
    let pending = generate_secret_hex()?;
    let digest = |key, secret: &str| {
        proof_digest(key, app, purpose, principal, &identifier, secret.as_bytes())
    };
    let record = ChallengeRecord {
        app: app.to_owned(),
        principal: principal.to_owned(),
        purpose: purpose.to_owned(),
        code_digest: digest(&keys.code, &code),
        link_digest: digest(&keys.link, &link),
        link_lookup: session_digest(&link),
        session_digest: session_digest(&pending),
        principal_digest: keys.limit_subject(app, "principal", principal),
        identifier,
        issued_at: now,
        expires_at,
        attempt_limit: policy.attempts(),
    };
    Ok(IssuedChallenge {
        record,
        secrets: DeliverySecrets {
            code: Some(code),
            link,
        },
        pending: PendingSession { token: pending },
    })
}

pub(crate) fn validate_scope(value: &str) -> Result<(), Error> {
    let valid = (1..=255).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != 0);
    valid.then_some(()).ok_or(Error::InvalidScope)
}

/// `now` must be Unix seconds: not negative and below
/// [`crate::LATEST_UNIX_SECONDS`]. A value in milliseconds (`Date.now()`)
/// is refused, so the mistake fails closed.
pub(crate) fn validate_now(now: i64) -> Result<(), Error> {
    (0..crate::LATEST_UNIX_SECONDS)
        .contains(&now)
        .then_some(())
        .ok_or(Error::InvalidPolicy)
}
