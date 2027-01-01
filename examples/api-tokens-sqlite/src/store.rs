//! Binds the statements of `api_tokens::sql` to SQLx, and runs a batch as a
//! D1 `batch` does.

use crate::HostError;
use api_tokens::sql::{self, Statement, Value};
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Sqlite, SqlitePool};

/// Binds the parameters of a contract statement, in the order `?1`, `?2`, ...
pub(crate) fn bound<'q>(
    statement: &Statement<'_>,
) -> sqlx::query::Query<'q, Sqlite, SqliteArguments> {
    statement
        .params()
        .iter()
        .fold(sqlx::query(statement.sql()), |query, value| match *value {
            Value::Integer(number) => query.bind(number),
            Value::Text(text) => query.bind(text.to_owned()),
            Value::Blob(bytes) => query.bind(bytes.to_vec()),
        })
}

/// Creates the schema of the storage contract ([`sql::SCHEMA`]).
pub async fn initialize(pool: &SqlitePool) -> Result<(), HostError> {
    sqlx::raw_sql(sql::SCHEMA)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| HostError::Unavailable)
}

/// Gives a database of 0.6.0 the schema of 0.7.0 ([`sql::MIGRATION_0_7`]).
/// A second run is an error and changes nothing.
pub async fn migrate_0_7(pool: &SqlitePool) -> Result<(), HostError> {
    sqlx::raw_sql(sql::MIGRATION_0_7)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| HostError::Unavailable)
}

/// Runs one statement as one unit and returns its rows.
pub(crate) async fn rows(
    pool: &SqlitePool,
    statement: &Statement<'_>,
) -> Result<Vec<SqliteRow>, HostError> {
    bound(statement)
        .fetch_all(pool)
        .await
        .map_err(|_| HostError::Unavailable)
}

/// Runs one statement as one unit and returns the number of changed rows.
pub(crate) async fn changes(
    pool: &SqlitePool,
    statement: &Statement<'_>,
) -> Result<u64, HostError> {
    bound(statement)
        .execute(pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(|_| HostError::Unavailable)
}

/// Runs statements the way a D1 `batch` does: in order, in one
/// transaction, with no branch between them; any error rolls back all of
/// them. Returns the rows of each statement.
pub async fn run_batch(
    pool: &SqlitePool,
    statements: &[Statement<'_>],
) -> Result<Vec<Vec<SqliteRow>>, HostError> {
    let unavailable = |_| HostError::Unavailable;
    let mut tx = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(unavailable)?;
    let mut results = Vec::with_capacity(statements.len());
    for statement in statements {
        results.push(
            bound(statement)
                .fetch_all(&mut *tx)
                .await
                .map_err(unavailable)?,
        );
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(results)
}
