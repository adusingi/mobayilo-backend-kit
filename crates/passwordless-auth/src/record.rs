//! The challenge policy and the new challenge row.

use crate::{DEFAULT_ATTEMPTS, DEFAULT_LIFETIME, Error, MAX_CHALLENGE_LIFETIME, ProofDigest};
use std::time::Duration;

/// Expiry and attempt policy copied into each durable record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChallengePolicy {
    lifetime: Duration,
    attempts: u32,
}

impl ChallengePolicy {
    /// Builds a policy. The lifetime must be from one second to
    /// [`MAX_CHALLENGE_LIFETIME`] (whole seconds count), and the attempt
    /// limit at least one.
    pub fn new(lifetime: Duration, attempts: u32) -> Result<Self, Error> {
        let seconds = lifetime.as_secs();
        if seconds == 0 || seconds > MAX_CHALLENGE_LIFETIME.as_secs() || attempts == 0 {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self { lifetime, attempts })
    }

    /// Time from issue to expiry. It is also the life of the pending session.
    pub fn lifetime(self) -> Duration {
        self.lifetime
    }

    /// Number of proofs that may be compared for one challenge. Every
    /// presented proof uses one, right or wrong (see [`crate::sql::reserve_code`]).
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

/// A new challenge row, as [`crate::issue`] makes it, for
/// [`crate::sql::issue`]. It intentionally has no `Debug`: keyed digests
/// should not be copied into ordinary logs.
///
/// There is no way to load a row back into this type: the only way to
/// compare a proof is a reservation ([`crate::sql::reserve_code`],
/// [`crate::sql::reserve_link`]).
pub struct ChallengeRecord {
    pub(crate) app: String,
    pub(crate) principal: String,
    pub(crate) purpose: String,
    pub(crate) identifier: String,
    pub(crate) code_digest: ProofDigest,
    pub(crate) link_digest: ProofDigest,
    pub(crate) link_lookup: [u8; 32],
    pub(crate) session_digest: [u8; 32],
    pub(crate) principal_digest: [u8; 32],
    pub(crate) issued_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) attempt_limit: u32,
}

impl ChallengeRecord {
    /// The application scope.
    pub fn app(&self) -> &str {
        &self.app
    }

    /// The principal (for example the account or email) the challenge is for.
    pub fn principal(&self) -> &str {
        &self.principal
    }

    /// The purpose scope, for example `sign-in`.
    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    /// The random challenge id: a lowercase UUID version 4. It is part of
    /// the link only; the code form does not need it.
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The keyed digest of the code (see [`ProofDigest`]).
    pub fn code_digest(&self) -> &ProofDigest {
        &self.code_digest
    }

    /// The keyed digest of the link token (see [`ProofDigest`]).
    pub fn link_digest(&self) -> &ProofDigest {
        &self.link_digest
    }

    /// SHA-256 of the pending-session token of the browser that asked: the
    /// browser binding of the code (see [`crate::session_digest`]).
    pub fn session_digest(&self) -> &[u8; 32] {
        &self.session_digest
    }

    /// Issue time in Unix seconds: the `now` given to [`crate::issue`].
    pub fn issued_at(&self) -> i64 {
        self.issued_at
    }

    /// Expiry in Unix seconds; a proof at or after it is refused.
    pub fn expires_at(&self) -> i64 {
        self.expires_at
    }

    /// Proofs that may be compared, copied from the policy at issue: for the
    /// link, and for the code unless the email carries only the link (then
    /// the stored code limit is 0).
    pub fn attempt_limit(&self) -> u32 {
        self.attempt_limit
    }
}
