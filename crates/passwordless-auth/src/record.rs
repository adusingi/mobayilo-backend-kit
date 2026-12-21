//! The challenge policy and the persistable challenge row.

use crate::issue::validate_scope;
use crate::random::valid_identifier;
use crate::{DEFAULT_ATTEMPTS, DEFAULT_LIFETIME, Error, ProofDigest};
use std::time::Duration;

/// Expiry and failed-attempt policy copied into each durable record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChallengePolicy {
    lifetime: Duration,
    attempts: u32,
}

impl ChallengePolicy {
    /// Builds a policy. The lifetime must be at least one second (and fit in
    /// `i64` seconds) and the failed-attempt limit at least one.
    pub fn new(lifetime: Duration, attempts: u32) -> Result<Self, Error> {
        if lifetime.as_secs() == 0 || lifetime.as_secs() > i64::MAX as u64 || attempts == 0 {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self { lifetime, attempts })
    }

    /// Time from issue to expiry.
    pub fn lifetime(self) -> Duration {
        self.lifetime
    }

    /// Number of failed proofs allowed before the challenge is refused.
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
    pub(crate) app: String,
    pub(crate) principal: String,
    pub(crate) purpose: String,
    pub(crate) identifier: String,
    pub(crate) revision: u64,
    pub(crate) code_digest: ProofDigest,
    pub(crate) link_digest: ProofDigest,
    pub(crate) expires_at: i64,
    pub(crate) attempts: u32,
    pub(crate) attempt_limit: u32,
    pub(crate) consumed_at: Option<i64>,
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

    /// The random challenge id: a lowercase UUID version 4.
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// The compare-and-swap revision; every accepted transition increments it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The keyed digest of the code (see [`ProofDigest`]).
    pub fn code_digest(&self) -> &ProofDigest {
        &self.code_digest
    }

    /// The keyed digest of the link token (see [`ProofDigest`]).
    pub fn link_digest(&self) -> &ProofDigest {
        &self.link_digest
    }

    /// Expiry in Unix seconds; a proof at or after it is refused.
    pub fn expires_at(&self) -> i64 {
        self.expires_at
    }

    /// Failed proofs recorded so far.
    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    /// Failed proofs allowed, copied from the policy at issue.
    pub fn attempt_limit(&self) -> u32 {
        self.attempt_limit
    }

    /// When the challenge was consumed, in Unix seconds; `None` while unused.
    pub fn consumed_at(&self) -> Option<i64> {
        self.consumed_at
    }
}
