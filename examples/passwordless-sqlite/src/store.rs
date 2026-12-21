//! The reference schema and the rows a host inserts before redemption.

use crate::bearer::{decode_hex, new_bearer, session_digest};
use crate::{SessionBearer, StorageError};
use passwordless_auth::ChallengeRecord;
use sqlx::SqlitePool;

/// Schema used by the reference. Applications must own and review their schema.
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS passwordless_challenges (
    app TEXT NOT NULL,
    purpose TEXT NOT NULL,
    identifier TEXT NOT NULL,
    principal TEXT NOT NULL,
    revision INTEGER NOT NULL,
    code_digest BLOB NOT NULL CHECK(length(code_digest) = 32),
    link_digest BLOB NOT NULL CHECK(length(link_digest) = 32),
    expires_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL,
    attempt_limit INTEGER NOT NULL,
    consumed_at INTEGER,
    PRIMARY KEY(app, purpose, identifier)
);
CREATE TABLE IF NOT EXISTS browser_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    principal TEXT NOT NULL,
    token_digest BLOB NOT NULL UNIQUE CHECK(length(token_digest) = 32),
    csrf_state BLOB NOT NULL CHECK(length(csrf_state) = 32),
    authorized INTEGER NOT NULL CHECK(authorized IN (0, 1)),
    expires_at INTEGER NOT NULL,
    retired_at INTEGER
);
CREATE TABLE IF NOT EXISTS authentication_causes (
    app TEXT NOT NULL,
    challenge_id TEXT NOT NULL,
    session_id INTEGER NOT NULL UNIQUE REFERENCES browser_sessions(id),
    PRIMARY KEY(app, challenge_id)
);
"#;

/// Creates the concrete reference schema.
pub async fn initialize(pool: &SqlitePool) -> Result<(), StorageError> {
    sqlx::raw_sql(SCHEMA)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| StorageError::Unavailable)
}

/// Inserts an issued pure challenge record into the durable reference table.
pub async fn insert_challenge(
    pool: &SqlitePool,
    record: &ChallengeRecord,
) -> Result<(), StorageError> {
    sqlx::query(
        r#"INSERT INTO passwordless_challenges
           (app, purpose, identifier, principal, revision, code_digest, link_digest,
            expires_at, attempts, attempt_limit, consumed_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(record.app())
    .bind(record.purpose())
    .bind(record.identifier())
    .bind(record.principal())
    .bind(i64::try_from(record.revision()).map_err(|_| StorageError::InvalidRecord)?)
    .bind(&record.code_digest()[..])
    .bind(&record.link_digest()[..])
    .bind(record.expires_at())
    .bind(i64::from(record.attempts()))
    .bind(i64::from(record.attempt_limit()))
    .bind(record.consumed_at())
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(|_| StorageError::Unavailable)
}

/// Creates a host-owned current browser session for a local demonstration.
pub async fn create_browser_session(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
    authorized: bool,
    expires_at: i64,
) -> Result<SessionBearer, StorageError> {
    let bearer = new_bearer()?;
    sqlx::query(
        r#"INSERT INTO browser_sessions
           (app, principal, token_digest, csrf_state, authorized, expires_at)
           VALUES (?, ?, ?, ?, ?, ?)"#,
    )
    .bind(app)
    .bind(principal)
    .bind(session_digest(bearer.token.as_bytes()).to_vec())
    .bind(
        decode_hex(&bearer.csrf)
            .ok_or(StorageError::Random)?
            .to_vec(),
    )
    .bind(if authorized { 1_i64 } else { 0_i64 })
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(|_| StorageError::Unavailable)?;
    Ok(bearer)
}
