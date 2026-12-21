//! Pure passwordless challenge issuance and transition proposals.
//!
//! This crate generates a six-digit code and an independent 256-bit link token,
//! while retaining only purpose-bound keyed digests in [`ChallengeRecord`].
//! [`evaluate`] never authenticates a browser or creates a reusable grant: its
//! successful result is only a compare-and-swap proposal for a host-owned durable
//! transaction. See the workspace SQLite reference for that transaction.
//!
//! The crate is pure: no I/O and no database dependency. The storage
//! contract for D1 and SQLite is in [`sql`]: the schema, and each statement
//! with its parameters, so that every mutation is one guarded `UPDATE` or one
//! atomic batch. [`SendLimits`] is the fail-closed policy for sign-in emails.
//!
//! Modules: `keys` derives keys and computes digests, `random` generates the
//! secrets, `record` holds the policy and the persistable row, `issue`
//! creates a challenge, `evaluate` checks a proof, `limits` decides whether
//! an email may be sent, [`sql`] is the storage contract.

use std::time::Duration;

mod evaluate;
mod issue;
mod keys;
mod limits;
mod random;
mod record;
pub mod sql;

pub use evaluate::{ConsumeProposal, Proof, Refusal, Transition, evaluate};
pub use issue::{DeliverySecrets, issue};
pub use keys::ChallengeKeys;
pub use limits::{SendDecision, SendLimits, SendRefusal};
pub use record::{ChallengePolicy, ChallengeRecord};

/// The default challenge lifetime: ten minutes (map decision D3).
pub const DEFAULT_LIFETIME: Duration = Duration::from_secs(10 * 60);
/// The default number of failed proof attempts allowed (map decision D3).
pub const DEFAULT_ATTEMPTS: u32 = 5;
/// A keyed SHA-256 proof digest stored by the host.
///
/// It is an HMAC-SHA256 over a domain tag, the length-prefixed app, purpose,
/// principal and challenge id, and the secret. Without the app's master key
/// it does not reveal the code or link, and it cannot be checked against a
/// guess.
pub type ProofDigest = [u8; 32];

/// Errors from configuration or operating-system randomness. No variant carries
/// a generated secret or key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The master key is not exactly 32 bytes, or key derivation failed.
    InvalidKey,
    /// The lifetime is zero or too large, the attempt limit is zero, a send
    /// limit is zero or inconsistent, or the clock value is negative or
    /// overflows the expiry.
    InvalidPolicy,
    /// An app, principal or purpose is not 1 to 255 visible ASCII bytes, or a
    /// restored row is inconsistent.
    InvalidScope,
    /// The operating-system random generator failed.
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

#[cfg(test)]
mod tests;
