//! Runs contract statements on SQLite: the schema, one statement as one
//! unit, and a D1 `batch` emulation.

use crate::StorageError;
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Sqlite, SqlitePool};
use stripe_protocol::sql::{Statement, Value};

/// Binds the parameters of a contract statement, in the order `?1`, `?2`, ...
fn bound(statement: &Statement) -> sqlx::query::Query<'static, Sqlite, SqliteArguments> {
    statement
        .params()
        .iter()
        .fold(sqlx::query(statement.sql()), |query, value| match value {
            Value::Null => query.bind(None::<i64>),
            Value::Integer(number) => query.bind(*number),
            Value::Text(text) => query.bind(text.clone()),
        })
}

/// Creates a schema of a storage contract (`topup_payments::sql::SCHEMA`
/// or `subscription_payments::sql::SCHEMA`).
pub async fn initialize(pool: &SqlitePool, schema: &'static str) -> Result<(), StorageError> {
    sqlx::raw_sql(schema)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| StorageError::Unavailable)
}

/// Runs one statement as one atomic unit (D1 `prepare(..).bind(..).all()`).
/// Returns its rows.
pub async fn run(pool: &SqlitePool, statement: &Statement) -> Result<Vec<SqliteRow>, StorageError> {
    bound(statement)
        .fetch_all(pool)
        .await
        .map_err(|_| StorageError::Unavailable)
}

/// Runs statements the way a D1 `batch` does: in order, in one transaction,
/// with no branch between them; any error rolls back all of them. Returns
/// the rows of each statement.
pub async fn run_batch(
    pool: &SqlitePool,
    statements: &[Statement],
) -> Result<Vec<Vec<SqliteRow>>, StorageError> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let mut results = Vec::with_capacity(statements.len());
    for statement in statements {
        let rows = bound(statement)
            .fetch_all(&mut *transaction)
            .await
            .map_err(|_| StorageError::Unavailable)?;
        results.push(rows);
    }
    transaction
        .commit()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    Ok(results)
}
