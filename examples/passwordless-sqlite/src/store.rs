//! Runs the statements of `passwordless_auth::sql` on SQLite: the schema,
//! the rows a host inserts before redemption, the send limits, and a D1
//! `batch` emulation.

use crate::bearer::{decode_hex, new_bearer, now_unix_seconds, session_digest};
use crate::{SessionBearer, StorageError};
use passwordless_auth::sql::{self, Statement, Value};
use passwordless_auth::{ChallengeKeys, ChallengeRecord, SendDecision, SendLimits};
use sqlx::sqlite::SqliteArguments;
use sqlx::{Sqlite, SqlitePool};

/// Binds the parameters of a contract statement, in the order `?1`, `?2`, ...
pub(crate) fn bound(
    statement: &Statement<'_>,
) -> sqlx::query::Query<'static, Sqlite, SqliteArguments> {
    statement
        .params()
        .iter()
        .fold(sqlx::query(statement.sql()), |query, value| match *value {
            Value::Null => query.bind(None::<i64>),
            Value::Integer(number) => query.bind(number),
            Value::Text(text) => query.bind(text.to_owned()),
            Value::Blob(bytes) => query.bind(bytes.to_vec()),
        })
}

/// Creates the schema of the storage contract ([`sql::SCHEMA`]).
pub async fn initialize(pool: &SqlitePool) -> Result<(), StorageError> {
    sqlx::raw_sql(sql::SCHEMA)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| StorageError::Unavailable)
}

/// Runs statements the way a D1 `batch` does: in order, in one transaction,
/// with no branch between them; any error rolls back all of them. Returns
/// the changed-row count of each statement.
pub async fn run_batch(
    pool: &SqlitePool,
    statements: &[Statement<'_>],
) -> Result<Vec<u64>, StorageError> {
    let mut tx = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let mut changes = Vec::with_capacity(statements.len());
    for statement in statements {
        let result = bound(statement)
            .execute(&mut *tx)
            .await
            .map_err(|_| StorageError::Unavailable)?;
        changes.push(result.rows_affected());
    }
    tx.commit().await.map_err(|_| StorageError::Unavailable)?;
    Ok(changes)
}

/// Stores an issued challenge with the issue batch ([`sql::issue`]): older
/// pending challenges of the principal stop working.
pub async fn insert_challenge(
    pool: &SqlitePool,
    record: &ChallengeRecord,
) -> Result<(), StorageError> {
    let changes = run_batch(pool, &sql::issue(record, now_unix_seconds())).await?;
    (changes.get(1) == Some(&1))
        .then_some(())
        .ok_or(StorageError::Unavailable)
}

/// Creates the pending session of a browser that asks for a code: the
/// browser binding. Only the SHA-256 digest of the token is stored.
pub async fn create_browser_session(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
    authorized: bool,
    expires_at: i64,
) -> Result<SessionBearer, StorageError> {
    let bearer = new_bearer()?;
    let digest = session_digest(bearer.token.as_bytes());
    let csrf = decode_hex(&bearer.csrf).ok_or(StorageError::Random)?;
    bound(&sql::insert_browser_session(
        app, principal, &digest, &csrf, authorized, expires_at,
    ))
    .execute(pool)
    .await
    .map_err(|_| StorageError::Unavailable)?;
    Ok(bearer)
}

/// Records one sign-in email if the limits allow it. `address` and `client`
/// must already be normalized; only their keyed digests are stored. Any
/// storage error refuses the send.
pub async fn record_send(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    limits: SendLimits,
    app: &str,
    address: &str,
    client: &str,
    now: i64,
) -> SendDecision {
    let address = keys.limit_subject(app, "address", address);
    let client = keys.limit_subject(app, "client", client);
    let written = bound(&sql::record_send(limits, app, &address, &client, now))
        .execute(pool)
        .await
        .map(|result| result.rows_affected());
    limits.decide(written)
}
