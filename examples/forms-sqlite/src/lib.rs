//! Async SQLx/SQLite reference host for the storage contract of `forms`.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `forms::sql` on a real
//! SQLite database the way a Worker runs them on D1: each statement is its
//! own atomic unit, with no interactive transaction around it, and other
//! requests run between the units.

use forms::sql::{self, SendDecision, Statement, Value};
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Row, Sqlite, SqlitePool};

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

/// Runs the record statement as one unit and gives its decision. A
/// failure of the storage is [`SendDecision::Unavailable`]: no mail
/// without a count.
pub async fn record(pool: &SqlitePool, record: &sql::Record) -> SendDecision {
    let rows: Result<Vec<SqliteRow>, _> = bound(record.statement()).fetch_all(pool).await;
    let replays: Result<Vec<i64>, ()> = rows.map_err(|_| ()).and_then(|rows| {
        rows.iter()
            .map(|row| row.try_get::<i64, _>("replays").map_err(|_| ()))
            .collect()
    });
    sql::decide(replays.as_deref().map_err(|_| ()))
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
