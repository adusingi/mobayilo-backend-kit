//! The storage contract for Cloudflare D1 and SQLite.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`]) and every
//! statement as a documented constant, and functions that pair a statement
//! with its parameters in the right order. A host runs them with its own
//! driver: `D1Database::prepare(..).bind(..)` and `batch` on a Worker, or a
//! SQLite transaction. The `passwordless-sqlite` example runs each one on a
//! real SQLite database.
//!
//! The rules that make the contract safe:
//!
//! - Every change to a challenge is one guarded `UPDATE`. Its `WHERE` clause
//!   repeats every check of [`crate::evaluate`] (revision, not consumed, not
//!   expired, attempts left), so a stale read can never authorize a write.
//! - Redemption is one atomic unit: [`redeem`] returns four statements that
//!   the host runs as ONE D1 `batch` (or in one SQLite transaction). The
//!   later statements select the claim that the first one wrote, so they do
//!   nothing when the claim fails, and the batch needs no branch.
//! - The send limits are one guarded `INSERT` ([`record_send`]).
//!
//! Parameters are numbered (`?1`, `?2`, ...); each statement uses every
//! number from 1 to its parameter count.

mod challenge;
mod schema;
mod sends;

pub use challenge::{
    CONSUME_CHALLENGE, INSERT_AUTHENTICATION_CAUSE, INSERT_BROWSER_SESSION, INSERT_CHALLENGE,
    INSERT_SIGNED_IN_SESSION, RECORD_WRONG_ATTEMPT, RETIRE_BROWSER_SESSION, SELECT_CHALLENGE,
    SELECT_SIGNED_IN_SESSION, SUPERSEDE_CHALLENGES, SessionRotation, insert_browser_session, issue,
    record_wrong_attempt, redeem, select_challenge, select_signed_in_session,
};
pub use schema::SCHEMA;
pub use sends::{PRUNE_CHALLENGES, PRUNE_SENDS, RECORD_SEND, prune, record_send};

/// One SQL parameter value. It deliberately has no `Debug`: parameters hold
/// keyed digests and session state.
#[derive(Clone, Copy)]
pub enum Value<'a> {
    /// SQL `NULL`.
    Null,
    /// A 64-bit integer (Unix seconds, counters, revisions).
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

/// Converts a revision for SQL. A revision above `i64::MAX` cannot occur (it
/// grows by one per transition); if it did, the guard would match no row.
pub(crate) fn revision(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(-1)
}
