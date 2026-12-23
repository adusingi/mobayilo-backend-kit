//! Async SQLx/SQLite reference host for the storage contract of
//! `newsletter`.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `newsletter::sql` on a
//! real SQLite database the way a Worker runs them on D1: the subscribe and
//! the read of the confirm page are one statement each, the confirm and
//! the unsubscribe one batch each (one transaction, as D1 `batch` runs it),
//! and other requests run between the units.

use newsletter::sql::{
    self, Confirm, ConfirmDecision, ConfirmPage, ConfirmPageDecision, Statement, Subscribe,
    SubscribeDecision, Unsubscribe, UnsubscribeDecision, Value,
};
use sqlx::sqlite::SqliteArguments;
use sqlx::{Row, Sqlite, SqlitePool};

/// The storage failed or was unreachable. It carries no address, no digest
/// and no text of the database engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// Binds the parameters of a contract statement, in the order `?1`, `?2`, ...
pub fn bound<'q>(statement: &Statement<'q>) -> sqlx::query::Query<'q, Sqlite, SqliteArguments> {
    statement
        .params()
        .iter()
        .fold(sqlx::query(statement.sql()), |query, value| match *value {
            Value::Null => query.bind(None::<&str>),
            Value::Integer(number) => query.bind(number),
            Value::Text(text) => query.bind(text),
            Value::Blob(bytes) => query.bind(bytes.as_slice()),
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

/// Runs the subscribe statement as one unit and gives its decision. A
/// failure of the storage is [`SubscribeDecision::Unavailable`]: no email.
pub async fn subscribe(pool: &SqlitePool, subscribe: Subscribe<'_>) -> SubscribeDecision {
    let rows = bound(&subscribe.statement())
        .fetch_all(pool)
        .await
        .map(|rows| rows.len())
        .map_err(|_| ());
    subscribe.decide(rows)
}

/// Runs the read of the confirm page (`GET`) and gives its decision. It
/// writes nothing.
pub async fn confirm_page(pool: &SqlitePool, page: &ConfirmPage<'_>) -> ConfirmPageDecision {
    let rows = bound(&page.statement())
        .fetch_all(pool)
        .await
        .and_then(|rows| {
            rows.iter()
                .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
                .collect::<Result<Vec<_>, sqlx::Error>>()
        })
        .map_err(|_| ());
    page.decide(rows)
}

/// Runs the unsubscribe batch as one transaction and gives its decision
/// from the rows of each statement.
pub async fn unsubscribe(pool: &SqlitePool, unsubscribe: &Unsubscribe<'_>) -> UnsubscribeDecision {
    let rows = batch(pool, &unsubscribe.statements()).await;
    unsubscribe.decide(rows.as_deref().map_err(|_| ()))
}

/// Runs the confirm batch as one transaction (`BEGIN IMMEDIATE`, as D1
/// runs a `batch`) and gives its decision from the rows of each statement.
pub async fn confirm(pool: &SqlitePool, confirm: &Confirm<'_>) -> ConfirmDecision {
    let rows = batch(pool, &confirm.statements()).await;
    confirm.decide(rows.as_deref().map_err(|_| ()))
}

/// The number of rows of each statement, in order, after one commit.
async fn batch(pool: &SqlitePool, statements: &[Statement<'_>]) -> Result<Vec<usize>, ()> {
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

/// Runs a statement that returns no row (forget, prune) as one unit;
/// returns the changed rows.
pub async fn execute(pool: &SqlitePool, statement: &Statement<'_>) -> Result<u64, Unavailable> {
    bound(statement)
        .execute(pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(|_| Unavailable)
}

#[cfg(test)]
mod tests;
