//! Async SQLx/SQLite reference host for the storage contract of `forms`.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `forms::sql` on a real
//! SQLite database the way a Worker runs them on D1: the record is one
//! batch (one transaction, as D1 `batch` runs it), the prune one
//! statement, and other requests run between the units.

use forms::sql::{self, SendDecision, Statement, Value};
use sqlx::sqlite::SqliteArguments;
use sqlx::{Sqlite, SqlitePool};

/// The storage failed or was unreachable. It carries no digest and no text
/// of the database engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// Binds the parameters of a contract statement, in the order `?1`, `?2`, ...
pub fn bound<'q>(statement: &Statement) -> sqlx::query::Query<'q, Sqlite, SqliteArguments> {
    statement
        .params()
        .iter()
        .fold(sqlx::query(statement.sql()), |query, value| match value {
            Value::Integer(number) => query.bind(*number),
            Value::Text(text) => query.bind(*text),
            Value::Blob(bytes) => query.bind(bytes.to_vec()),
        })
}

/// Creates the schema of the storage contract ([`sql::SCHEMA`]).
pub async fn initialize(pool: &SqlitePool) -> Result<(), Unavailable> {
    sqlx::raw_sql(sql::SCHEMA)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| Unavailable)
}

/// Runs the record batch as one transaction (`BEGIN IMMEDIATE`, as D1
/// runs a `batch`) and gives its decision from the rows of each statement.
/// A failure of the storage is [`SendDecision::Unavailable`]: no mail
/// without a count.
pub async fn record(pool: &SqlitePool, record: &sql::Record) -> SendDecision {
    record.decide(
        batch(pool, record.statements())
            .await
            .as_deref()
            .map_err(|_| ()),
    )
}

/// The number of rows of each statement, in order, after one commit.
async fn batch(pool: &SqlitePool, statements: &[Statement]) -> Result<Vec<usize>, ()> {
    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await.map_err(|_| ())?;
    let mut rows = Vec::with_capacity(statements.len());
    for statement in statements {
        let found = bound(statement)
            .fetch_all(&mut *transaction)
            .await
            .map_err(|_| ())?;
        rows.push(found.len());
    }
    transaction.commit().await.map_err(|_| ())?;
    Ok(rows)
}

/// Runs the prune statement as one unit; returns the deleted rows.
pub async fn prune(pool: &SqlitePool, statement: &Statement) -> Result<u64, Unavailable> {
    bound(statement)
        .execute(pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(|_| Unavailable)
}

#[cfg(test)]
mod tests;
