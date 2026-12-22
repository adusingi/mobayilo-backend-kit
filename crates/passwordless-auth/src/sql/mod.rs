//! The storage contract for Cloudflare D1 and SQLite.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`]) and every
//! statement as a documented constant, and functions that pair a statement
//! with its parameters in the right order. A host runs them with its own
//! driver: `D1Database::prepare(..).bind(..)` and `batch` on a Worker, or a
//! SQLite transaction. The `passwordless-sqlite` example runs each one on a
//! real SQLite database, and models D1 (no interactive transaction).
//!
//! The rules that make the contract safe, also on D1, where each statement
//! or batch is one atomic unit and other requests run between units:
//!
//! 1. **Issue** is one batch ([`issue`]): the send limit, the supersede and
//!    the insert. A refused send issues nothing; past the code cap the
//!    challenge accepts the link only.
//! 2. **Reserve, then compare.** A proof is compared only on a
//!    [`crate::Reservation`], and only [`Reserve::reserved`] makes one, from
//!    the row of a guarded `UPDATE … SET attempts = attempts + 1 … WHERE
//!    attempts < attempt_limit … RETURNING` ([`reserve_code`],
//!    [`reserve_link`]). Each slot is one increment that no statement takes
//!    back, so at most `attempt_limit` proofs are ever compared. The browser
//!    binding is in the `WHERE` clause, so a proof from another browser is
//!    never compared. A link reserves only with the one-time nonce of the
//!    newest confirm page of the same browser ([`open_confirm`],
//!    [`LinkConfirmation`]), so a forged cross-site `POST` reserves nothing.
//! 3. **Redeem** is one atomic batch ([`redeem`]): the claim, then the
//!    session insert and its cause, which select the claim that the first
//!    statement wrote, so they do nothing when the claim fails.
//! 4. **One refusal.** No reservation, a wrong proof and a lost claim all
//!    give the same reply.
//!
//! 5. **Sign-out retires** a session ([`retire_session`]); it never
//!    deletes one. "Sign out everywhere" ([`retire_principal_sessions`]) is
//!    one batch that retires every session of the principal and consumes
//!    its open challenges.
//!
//! Time: the host binds `now` in Unix **seconds**, below
//! [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
//! `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds. The
//! redeem claim, the expiry of the new session (the clock of the database
//! plus a [`crate::SessionLifetime`]) and the sign-out read the time of the
//! database instead, so a delayed batch cannot use a stale clock.
//!
//! Parameters are numbered (`?1`, `?2`, ...); each statement uses every
//! number from 1 to its parameter count.

/// The time of the database in Unix seconds, read by the statement itself
/// (SQLite and D1 core function; one value per statement).
macro_rules! db_now {
    () => {
        "CAST(strftime('%s', 'now') AS INTEGER)"
    };
}

mod challenge;
mod confirm;
mod reserve;
mod schema;
mod sends;
mod session;

pub use challenge::{
    CONSUME_CHALLENGE, INSERT_AUTHENTICATION_CAUSE, INSERT_CHALLENGE, INSERT_SIGNED_IN_SESSION,
    Redeem, SUPERSEDE_CHALLENGES, SessionRotation, issue, redeem,
};
pub use confirm::{LinkConfirmation, OPEN_CONFIRM, OpenConfirm, open_confirm};
pub use reserve::{
    RESERVE_CODE_ATTEMPT, RESERVE_LINK_ATTEMPT, Reserve, reserve_code, reserve_link,
};
pub use schema::{MIGRATION_0_3, SCHEMA};
pub use sends::{
    PRUNE_AUTHENTICATION_CAUSES, PRUNE_BROWSER_SESSIONS, PRUNE_CHALLENGES, PRUNE_SENDS,
    RECORD_SEND, SendSubject, prune,
};
pub use session::{
    CONSUME_PRINCIPAL_CHALLENGES, RETIRE_PRINCIPAL_SESSIONS, RETIRE_SESSION,
    SELECT_SIGNED_IN_SESSION, retire_principal_sessions, retire_session, select_signed_in_session,
};

/// One SQL parameter value. It deliberately has no `Debug`: parameters hold
/// keyed digests and session state.
#[derive(Clone, Copy)]
pub enum Value<'a> {
    /// SQL `NULL`.
    Null,
    /// A 64-bit integer (Unix seconds, counters, markers).
    Integer(i64),
    /// UTF-8 text (app, purpose, principal, challenge id).
    Text(&'a str),
    /// Bytes (digests and CSRF state, always 32 bytes).
    Blob(&'a [u8]),
}

/// A statement and its parameters, in the order of `?1`, `?2`, ...
pub struct Statement<'a> {
    sql: &'static str,
    params: Vec<Value<'a>>,
}

impl<'a> Statement<'a> {
    pub(crate) fn new(sql: &'static str, params: Vec<Value<'a>>) -> Self {
        Self { sql, params }
    }

    /// The SQL text: one of the constants of this module.
    pub fn sql(&self) -> &'static str {
        self.sql
    }

    /// The parameters; element `n` binds `?n+1`.
    pub fn params(&self) -> &[Value<'a>] {
        &self.params
    }
}
