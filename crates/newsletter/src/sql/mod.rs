//! The storage contract for Cloudflare D1 and SQLite.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`]) and
//! each statement as a documented constant, and functions that pair a
//! statement with its parameters in the right order. A host runs them with
//! its own driver: `D1Database::prepare(..).bind(..)` and `batch` on a
//! Worker, or SQLx on SQLite. The `newsletter-sqlite` example runs each one
//! on a real SQLite database, with requests at the same time.
//!
//! 1. **Subscribe** ([`subscribe`]) is ONE statement ([`SUBSCRIBE`]): an
//!    insert, or an update of a pending or unsubscribed row of the same
//!    inbox, only while the send limits of the inbox allow a new
//!    confirmation email. A confirmed inbox and a refused repeat write
//!    nothing. [`Subscribe::decide`] gives the token only when the row was
//!    written.
//! 2. **Confirm page** ([`confirm_page`], [`CONFIRM_PAGE`]) reads the row
//!    of a link for the `GET` and writes nothing: ask, "already
//!    confirmed", or "this link does not work".
//! 3. **Confirm** ([`confirm`]) is ONE batch of two statements
//!    ([`CONFIRM`], [`FIND_CONFIRMED`]), only for a `POST`, with the name
//!    and the consent version of that `POST`. [`Confirm::decide`] tells
//!    "confirmed now", "already confirmed" and "this link does not work"
//!    apart.
//! 4. **Unsubscribe** ([`unsubscribe`]) is ONE batch of two statements
//!    ([`UNSUBSCRIBE`], [`FIND_UNSUBSCRIBED`]), only for a `POST`.
//!    [`Unsubscribe::decide`] tells "now", "before" and "no such
//!    subscription any more" apart.
//! 5. **Care**: [`confirmed_page`] reads the confirmed subscribers in pages
//!    by id; [`count_by_state`] counts a list in one statement;
//!    [`forget`] deletes one address from every list; [`prune`] deletes
//!    pending rows after 30 days (never a row that was unsubscribed). Run
//!    the prune from a cron trigger.
//!
//! Time: the host binds `now` in Unix **seconds**, below
//! [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
//! `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds.
//! Integers are all below 2^53, so a JavaScript number holds them exactly.
//! Parameters are numbered (`?1`, `?2`, ...); each statement uses every
//! number from 1 to its parameter count.

mod care;
mod confirm;
mod confirm_page;
mod schema;
mod subscribe;
mod unsubscribe;

pub use care::{
    CONFIRMED_PAGE, COUNT_BY_STATE, FORGET, Forget, MAX_PAGE_ROWS, PRUNE_KEEP_SECONDS,
    PRUNE_PENDING, confirmed_page, count_by_state, forget, prune,
};
pub use confirm::{
    CONFIRM, Confirm, ConfirmDecision, ConfirmPolicy, FIND_CONFIRMED, MAX_VALID_DAYS,
    MIN_VALID_DAYS, confirm,
};
pub use confirm_page::{CONFIRM_PAGE, ConfirmPage, ConfirmPageDecision, confirm_page};
pub use schema::SCHEMA;
pub use subscribe::{
    BETWEEN_SENDS_SECONDS, SENDS_PER_DAY, SUBSCRIBE, Subscribe, SubscribeDecision,
    UNSUBSCRIBED_BETWEEN_SENDS_SECONDS, subscribe,
};
pub use unsubscribe::{
    FIND_UNSUBSCRIBED, UNSUBSCRIBE, Unsubscribe, UnsubscribeDecision, unsubscribe,
};

/// The highest subscriber id that the crate accepts: 2^53 - 1, so a
/// JavaScript number holds it exactly.
pub const MAX_ID: i64 = (1 << 53) - 1;

/// One SQL parameter value. It deliberately has no `Debug`: parameters hold
/// addresses, names and digests.
#[derive(Clone, Copy)]
pub enum Value<'a> {
    /// SQL `NULL` (no name).
    Null,
    /// A 64-bit integer below 2^53 (Unix seconds, ids, limits).
    Integer(i64),
    /// UTF-8 text (list, address, name, labels).
    Text(&'a str),
    /// 32 bytes (a keyed digest). Bind it as a BLOB: a `Uint8Array` on D1.
    Blob(&'a [u8; 32]),
}

/// A statement and its parameters, in the order of `?1`, `?2`, ... It
/// deliberately has no `Debug`.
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
