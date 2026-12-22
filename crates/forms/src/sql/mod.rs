//! The storage contract for Cloudflare D1 and SQLite: one send per stamp
//! and the daily limits.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`]) and
//! each statement as a documented constant, and functions that pair a
//! statement with its parameters in the right order. A host runs them with
//! its own driver: `D1Database::prepare(..).bind(..)` on a Worker, or SQLx
//! on SQLite. The `forms-sqlite` example runs them on a real SQLite
//! database, with requests at the same time.
//!
//! 1. **Record** ([`record`]) is ONE batch of two statements (a D1
//!    `batch`, one transaction on SQLite). It runs after every other check
//!    and before the send. [`RECORD_SEND`] stores the send only while the
//!    stamp is new and no daily limit is reached; the three counts and the
//!    insert are one atomic unit, so parallel requests cannot pass a limit
//!    together. A known stamp runs none of the counts and writes nothing.
//!    [`FIND_STAMP`] then says whether the stamp is stored, so a second send
//!    of a stamp is told apart from a reached limit. [`Record::decide`]
//!    reads the rows of both.
//! 2. **Prune** ([`prune`], [`PRUNE_SENDS`]) deletes the rows older than 7
//!    days: they no longer count, and no stamp can come back. Run it from a
//!    cron trigger.
//!
//! Time: the host binds `now` in Unix **seconds**, below
//! [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
//! `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds.
//! Integers are all below 2^53, so a JavaScript number holds them exactly.
//! Parameters are numbered (`?1`, `?2`, ...); each statement uses every
//! number from 1 to its parameter count.

mod record;
mod schema;

pub use record::{
    DailyLimits, FIND_STAMP, MAX_DAILY_LIMIT, PRUNE_KEEP_SECONDS, PRUNE_SENDS, RECORD_SEND, Record,
    SendDecision, prune, record,
};
pub use schema::SCHEMA;

/// One SQL parameter value. It deliberately has no `Debug`: parameters
/// hold keyed digests.
#[derive(Clone)]
pub enum Value {
    /// A 64-bit integer below 2^53 (Unix seconds, limits).
    Integer(i64),
    /// UTF-8 text (the form name).
    Text(&'static str),
    /// 32 bytes (a keyed digest). Bind it as a BLOB: a `Uint8Array` on D1.
    Blob([u8; 32]),
}

/// A statement and its parameters, in the order of `?1`, `?2`, ... It
/// deliberately has no `Debug`.
pub struct Statement {
    sql: &'static str,
    params: Vec<Value>,
}

impl Statement {
    pub(crate) fn new(sql: &'static str, params: Vec<Value>) -> Self {
        Self { sql, params }
    }

    /// The SQL text: one of the constants of this module.
    pub fn sql(&self) -> &'static str {
        self.sql
    }

    /// The parameters; element `n` binds `?n+1`.
    pub fn params(&self) -> &[Value] {
        &self.params
    }
}
