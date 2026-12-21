//! Async SQLx/SQLite reference for atomic passwordless redemption.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `passwordless_auth::sql`
//! on a real SQLite database, so it is the executable proof of the storage
//! contract that a Worker uses with D1. Every successful redemption uses an
//! owned `BEGIN IMMEDIATE` transaction to consume one challenge, check the
//! current browser session (the browser binding), retire that session, and
//! insert exactly one replacement session with a unique authentication
//! cause. Sessions are stored only as SHA-256 digests of their tokens.
//! Bearer material is returned only after an acknowledged commit.
//!
//! Modules: `store` creates the schema, inserts rows, records sends and
//! emulates a D1 batch; `redeem` runs the redemption transaction; `bearer`
//! makes and digests session secrets.

mod bearer;
mod redeem;
mod store;

pub use redeem::redeem_and_rotate;
pub use store::{create_browser_session, initialize, insert_challenge, record_send, run_batch};

use passwordless_auth::{Proof, Refusal};

/// A database failure whose raw engine text is intentionally not exposed by
/// this reusable boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The database failed or was unreachable.
    Unavailable,
    /// A stored row does not form a valid challenge record.
    InvalidRecord,
    /// The operating-system random generator failed.
    Random,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "passwordless storage is unavailable",
            Self::InvalidRecord => "passwordless durable record is invalid",
            Self::Random => "secure random generation failed",
        })
    }
}

impl std::error::Error for StorageError {}

/// A current or newly issued browser bearer. It deliberately has no `Debug`,
/// `Display`, `Clone`, or serialization implementation.
pub struct SessionBearer {
    pub(crate) token: String,
    pub(crate) csrf: String,
}

impl SessionBearer {
    /// The session token: 32 random bytes as 64 lowercase hexadecimal characters.
    /// The database keeps only its SHA-256 digest.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The CSRF state bound to the session, in the same form as the token.
    pub fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The bounded result of the authoritative database operation.
pub enum RedeemOutcome {
    /// A wrong proof durably consumed one attempt.
    InvalidProof {
        /// The failed-attempt count after this attempt.
        attempts: u32,
    },
    /// The proof was refused without a mutation.
    Refused(Refusal),
    /// Current browser authorization did not permit session rotation.
    AuthorizationDenied,
    /// Another durable operation changed the expected row.
    Contended,
    /// The commit result was not acknowledged. No bearer is available and the
    /// caller must restart login; rollback or safe retry is not promised.
    CommitUnknown,
    /// Storage failed before an acknowledged commit.
    Unavailable,
    /// One fresh bearer became usable after commit.
    Authenticated(SessionBearer),
}

/// Inputs to one exact app/purpose/challenge redemption.
pub struct RedeemRequest<'a> {
    /// The application scope of the challenge and session.
    pub app: &'a str,
    /// The challenge purpose, for example `sign-in`.
    pub purpose: &'a str,
    /// The challenge identifier from issuance.
    pub challenge_id: &'a str,
    /// The code or link token the user presented.
    pub proof: Proof<'a>,
    /// The browser's current session token; that session must be authorized,
    /// unexpired and for the challenge's principal.
    pub current_session_token: &'a str,
    /// Host-selected expiry for the replacement session. It is still bounded by
    /// the current session expiry in this reference.
    pub requested_session_expires_at: i64,
}

#[cfg(test)]
mod tests;
