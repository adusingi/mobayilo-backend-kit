//! The storage contract for Cloudflare D1 and SQLite.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`]) and each
//! statement as a documented constant, and functions that pair a statement
//! with its parameters in the right order. Each statement is one atomic unit.
//!
//! 1. **Insert** ([`insert`]) adds one record. It is a normal statement, so it
//!    can also be a part of the batch that makes the change.
//! 2. **List** ([`list`], [`list_for_token`]) reads one page of one principal,
//!    newest first. The cursor is the id of the last row of the page before,
//!    so a new record never moves a page. A page reads only its own rows.
//! 3. **Prune** ([`prune`], [`prune_principal`]) removes old records, at most
//!    [`MAX_ROWS`] in one run.
//!
//! Nothing changes a record after its insert.
//!
//! Parameters are numbered (`?1`, `?2`, ...); each statement uses every
//! number from 1 to its parameter count. Integers are all below 2^53, so a
//! JavaScript number holds them exactly.

mod read;
mod schema;
mod write;

pub use read::{LIST_ACTIVITY, LIST_TOKEN_ACTIVITY, list, list_for_token};
pub use schema::SCHEMA;
pub use write::{
    INSERT_ACTIVITY, PRUNE_ACTIVITY, PRUNE_PRINCIPAL_ACTIVITY, insert, prune, prune_principal,
};

use crate::Error;
use std::borrow::Cow;

/// The most rows of one page, and of one run of a prune.
pub const MAX_ROWS: u32 = 1_000;

/// One SQL parameter value. It deliberately has no `Debug`: parameters hold
/// principals.
#[derive(Clone)]
pub enum Value<'a> {
    /// SQL `NULL` (no target).
    Null,
    /// A 64-bit integer below 2^53 (Unix seconds, ids, numbers of rows).
    Integer(i64),
    /// UTF-8 text.
    Text(Cow<'a, str>),
}

/// A statement and its parameters, in the order of `?1`, `?2`, ... It
/// deliberately has no `Debug`.
pub struct Statement<'a> {
    sql: &'static str,
    params: Vec<Value<'a>>,
}

impl<'a> Statement<'a> {
    fn new(sql: &'static str, params: Vec<Value<'a>>) -> Self {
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

/// An app or a principal as a parameter.
fn scope(value: &str) -> Result<Value<'_>, Error> {
    Ok(Value::Text(Cow::Borrowed(crate::check::scope(value)?)))
}

/// A number of rows as a parameter: 1 to [`MAX_ROWS`].
fn rows(limit: u32) -> Result<Value<'static>, Error> {
    if !(1..=MAX_ROWS).contains(&limit) {
        return Err(Error::InvalidInput);
    }
    Ok(Value::Integer(i64::from(limit)))
}
