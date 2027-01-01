//! Runs the statements of the logic crates on D1. Each statement is one
//! atomic unit and each batch is one transaction; nothing else is atomic.
//!
//! ```ignore
//! let active = sql::list(APP, principal)?;             // api_tokens::sql
//! let rows: Vec<TokenRow> = d1::rows(&db, &active).await?;
//! let changed = d1::run(&db, &sql::revoke(APP, principal, id, now())?).await?;
//! ```
//!
//! D1 gives a BLOB column as an array of numbers; a `Vec<u8>` field reads it.

mod statement;

pub use statement::{MAX_INTEGER, Param, Statement};

use crate::Error;
use serde::de::{DeserializeOwned, IgnoredAny};
use worker::js_sys::Uint8Array;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, D1Result};

/// Binds `statement`: an integer as a number, a text as a string, bytes as a
/// `Uint8Array`, and `NULL` as `null`. Use it for a statement that runs later,
/// for example in `wait_until`; else use the functions below.
pub fn prepare(db: &D1Database, statement: &impl Statement) -> Result<D1PreparedStatement, Error> {
    bind(db, statement.sql(), &statement.params())
}

fn bind(db: &D1Database, sql: &str, params: &[Param<'_>]) -> Result<D1PreparedStatement, Error> {
    let values = params
        .iter()
        .map(|param| {
            Ok(match *param {
                Param::Null => JsValue::NULL,
                Param::Integer(n) => JsValue::from_f64(statement::number(n)?),
                Param::Text(text) => JsValue::from_str(text),
                Param::Blob(bytes) => Uint8Array::from(bytes).into(),
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    db.prepare(sql).bind(&values).map_err(|_| Error::Bind)
}

/// Runs one statement and gives its rows.
pub async fn rows<T: DeserializeOwned>(
    db: &D1Database,
    statement: &impl Statement,
) -> Result<Vec<T>, Error> {
    let result = prepare(db, statement)?.all().await;
    result
        .map_err(|_| Error::Run)?
        .results()
        .map_err(|_| Error::Row)
}

/// Runs one statement and gives its row, if there is one. More than one row
/// is [`Error::ManyRows`].
pub async fn one<T: DeserializeOwned>(
    db: &D1Database,
    statement: &impl Statement,
) -> Result<Option<T>, Error> {
    let mut found = rows(db, statement).await?;
    match found.len() {
        0 | 1 => Ok(found.pop()),
        _ => Err(Error::ManyRows),
    }
}

/// Runs one statement and gives the number of rows that it changed. Some
/// guards of the crates are read from this number: 0 means that the guard
/// refused.
pub async fn run(db: &D1Database, statement: &impl Statement) -> Result<usize, Error> {
    changes(
        &prepare(db, statement)?
            .run()
            .await
            .map_err(|_| Error::Run)?,
    )
}

/// Runs the statements as ONE batch, in order: all of them or none.
pub async fn batch(db: &D1Database, statements: &[impl Statement]) -> Result<Batch, Error> {
    let prepared = statements
        .iter()
        .map(|statement| prepare(db, statement))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Batch(db.batch(prepared).await.map_err(|_| Error::Run)?))
}

/// The results of a batch, one for each statement, in order.
pub struct Batch(Vec<D1Result>);

impl Batch {
    /// The rows of statement `index` (the first one is 0).
    pub fn rows<T: DeserializeOwned>(&self, index: usize) -> Result<Vec<T>, Error> {
        let result = self.0.get(index).ok_or(Error::Result)?;
        result.results().map_err(|_| Error::Row)
    }

    /// The number of rows that each statement returned.
    pub fn row_counts(&self) -> Result<Vec<usize>, Error> {
        (0..self.0.len())
            .map(|index| Ok(self.rows::<IgnoredAny>(index)?.len()))
            .collect()
    }

    /// The number of rows that statement `index` changed.
    pub fn changes(&self, index: usize) -> Result<usize, Error> {
        changes(self.0.get(index).ok_or(Error::Result)?)
    }
}

/// A result without the number is an error, not "nothing changed".
fn changes(result: &D1Result) -> Result<usize, Error> {
    let meta = result.meta().ok().flatten();
    meta.and_then(|meta| meta.changes).ok_or(Error::Result)
}
