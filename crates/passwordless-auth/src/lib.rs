//! Pure passwordless challenge issuance and proof comparison.
//!
//! This crate generates a six-digit code, an independent 256-bit link token
//! and a pending-session token for the asking browser, while retaining only
//! keyed digests in [`ChallengeRecord`]. Only a send decision
//! ([`IssuedChallenge::decide`]) releases the secrets. A proof is compared only
//! on a reserved attempt ([`Reservation`]): the host first runs a guarded
//! `UPDATE` that counts the attempt, then [`evaluate`] compares, then one
//! atomic batch consumes the challenge and creates the session. So at most
//! the attempt limit of proofs is ever compared for one challenge, also on
//! Cloudflare D1, which has no interactive transaction. A link signs in only
//! through a confirm page whose one-time nonce binds the `POST` to the
//! browser that opened it.
//!
//! The crate is pure: no I/O and no database dependency. The storage
//! contract for D1 and SQLite is in [`sql`]: the schema, and each statement
//! with its parameters. [`SendLimits`] is the fail-closed policy for sign-in
//! emails, and it is part of the issue batch.
//!
//! Modules: `keys` derives keys and computes digests, `random` generates the
//! secrets, `record` holds the policy and the new row, `issue` creates a
//! challenge, `reservation` holds a reserved attempt, `evaluate` compares a
//! proof, `session` hashes tokens, checks CSRF state and bounds the session
//! lifetime, `web` makes the cookie headers and checks the origin of a
//! form, `request` parses the raw query, form and `Cookie` header of the
//! confirm step, `limits` decides
//! whether an email may be sent, [`sql`] is the storage contract.

use std::time::Duration;

mod evaluate;
mod issue;
mod keys;
mod limits;
mod random;
mod record;
mod request;
mod reservation;
mod session;
pub mod sql;
mod web;

pub use evaluate::{ConsumeProposal, Verdict, evaluate};
pub use issue::{Delivery, DeliverySecrets, IssuedChallenge, PendingSession, issue};
pub use keys::ChallengeKeys;
pub use limits::{
    CodePolicy, DEFAULT_APP_CODE_MAILS_PER_HOUR, DEFAULT_NETWORK_MAILS_PER_DAY, SendDecision,
    SendLimits, SendRefusal,
};
pub use record::{ChallengePolicy, ChallengeRecord};
pub use reservation::{Reservation, ReservedRow};
pub use session::{MAX_SESSION_LIFETIME, SessionLifetime, csrf_matches, session_digest};
pub use web::{
    CONFIRM_COOKIE_PREFIX, MAX_CONFIRM_FORM_BYTES, MAX_COOKIE_HEADER_BYTES, PENDING_COOKIE,
    clear_cookie, request_is_same_origin, set_cookie,
};

/// The default challenge lifetime: ten minutes (map decision D3).
pub const DEFAULT_LIFETIME: Duration = Duration::from_secs(10 * 60);
/// The longest challenge lifetime that [`ChallengePolicy::new`] accepts: one
/// hour (review 10, N3). The send-limit bounds of the README assume it.
pub const MAX_CHALLENGE_LIFETIME: Duration = Duration::from_secs(60 * 60);
/// The default number of proofs compared per challenge (map decision D3).
pub const DEFAULT_ATTEMPTS: u32 = 5;
/// Every `now` that the host passes is Unix **seconds** below this value
/// (10^11, the year 5138). A value in milliseconds is above it and is
/// refused. On a Worker: `Math.floor(Date.now() / 1000)`, or in Rust
/// `(js_sys::Date::now() / 1000.0).floor() as i64`.
pub const LATEST_UNIX_SECONDS: i64 = 100_000_000_000;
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
    /// A challenge or session lifetime is zero or above its maximum, the
    /// attempt limit is zero, a send limit is zero or inconsistent, or the
    /// clock value is negative or not below [`LATEST_UNIX_SECONDS`] (for
    /// example milliseconds).
    InvalidPolicy,
    /// An app, principal or purpose is not 1 to 255 visible ASCII bytes, or a
    /// returned row is not the row that the reservation wrote.
    InvalidScope,
    /// A request of the link confirm flow has the wrong method, or a field
    /// is missing, repeated or malformed (see [`sql::open_confirm`] and
    /// [`sql::LinkConfirmation::from_post`]).
    InvalidRequest,
    /// The operating-system random generator failed.
    Random,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidKey => "passwordless key must contain exactly 32 bytes",
            Self::InvalidPolicy => "passwordless challenge policy is invalid",
            Self::InvalidScope => "passwordless challenge scope is invalid",
            Self::InvalidRequest => "passwordless confirm request is invalid",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
