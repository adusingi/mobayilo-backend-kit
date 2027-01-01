//! The storage contract for Cloudflare D1 and SQLite.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`], and
//! [`MIGRATION_0_7`] for a database of an earlier release) and every
//! statement as a documented constant, and functions that pair a statement
//! with its parameters in the right order. A host runs them with its own
//! driver: `D1Database::prepare(..).bind(..)` and `batch` on a Worker, or
//! SQLx on SQLite. The `api-tokens-sqlite` example runs each one on a real
//! SQLite database as a separate unit, as on D1.
//!
//! The rules that make the contract safe on D1, where each statement or
//! batch is one atomic unit and other requests run between units:
//!
//! 1. **Create** is one statement ([`create`] with [`CreateMode::AtMost`]):
//!    the insert counts the active tokens of the principal in its own
//!    `WHERE`, so two requests at the same time cannot pass the limit.
//!    [`CreateMode::Replace`] is one batch: insert the new token only while
//!    the newest active token is the one that the owner saw, then revoke
//!    the older active tokens only when the insert happened. Of two
//!    `Replace` batches of the same page, the second stores nothing and
//!    revokes nothing. [`Create::stored_id`] reads the results of both
//!    modes; after an unknown outcome [`Create::find_new`] finds the new
//!    token by its digest.
//! 2. **Find** ([`find_active`]) looks a token up by app and digest, and
//!    the crate compares the stored digest again with `subtle`
//!    ([`FindActive::accepted`]). A revoked token is never found.
//! 3. **Touch** ([`touch`]) writes "last used" with one guarded `UPDATE`:
//!    at most once per [`TouchInterval`] (default one hour), also when
//!    requests run at the same time, and never on a revoked token.
//! 4. **Revoke** ([`revoke`]) needs the id **and** the principal, so one
//!    account cannot revoke the token of another. [`revoke_all`] revokes
//!    every active token of a principal. Rows are never deleted.
//! 5. **Import** ([`import`]) inserts a digest that another system made
//!    with the same rule; a digest that is already stored changes nothing.
//! 6. **Permissions** ([`set_permissions`]) are changed by id **and**
//!    principal, on an active token only, in one statement.
//!
//! Time: the host binds `now` in Unix **seconds**, below
//! [`crate::LATEST_UNIX_SECONDS`] (on a Worker,
//! `Math.floor(Date.now() / 1000)`); a builder refuses milliseconds.
//! Integers are all below 2^53, so a JavaScript number holds them exactly.
//!
//! Parameters are numbered (`?1`, `?2`, ...); each statement uses every
//! number from 1 to its parameter count.

mod create;
mod created;
mod lookup;
mod manage;
mod schema;

pub use create::{
    CREATE_TOKEN, CreateMode, IMPORT_TOKEN, INSERT_REPLACING_TOKEN, MAX_ACTIVE_LIMIT,
    REVOKE_REPLACED_TOKENS, create, import,
};
pub use created::{Create, FIND_NEW_TOKEN};
pub use lookup::{
    ActiveToken, DEFAULT_TOUCH_INTERVAL, FIND_ACTIVE_TOKEN, FindActive, FoundRow,
    MAX_TOUCH_INTERVAL, TOUCH_TOKEN, TouchInterval, find_active, touch,
};
pub use manage::{
    LIST_TOKENS, REVOKE_PRINCIPAL_TOKENS, REVOKE_TOKEN, SET_TOKEN_PERMISSIONS, list, revoke,
    revoke_all, set_permissions,
};
pub use schema::{MIGRATION_0_7, SCHEMA};

/// One SQL parameter value. It deliberately has no `Debug`: parameters hold
/// digests and principals.
#[derive(Clone, Copy)]
pub enum Value<'a> {
    /// A 64-bit integer below 2^53 (Unix seconds, ids, limits).
    Integer(i64),
    /// UTF-8 text (app, principal, name, hint, permissions).
    Text(&'a str),
    /// Bytes (a digest, always 32 bytes). Bind it as a BLOB: a
    /// `Uint8Array` on D1.
    Blob(&'a [u8]),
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
