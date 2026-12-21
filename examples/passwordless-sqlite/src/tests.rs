//! Tests against a real SQLite file with two independent connections.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod batch;
mod defaults;
mod limits;
mod races;
mod rollback;

use crate::bearer::{now_unix_seconds, random_hex};
use crate::{RedeemRequest, SessionBearer, create_browser_session, initialize, insert_challenge};
use passwordless_auth::{ChallengeKeys, ChallengePolicy, ChallengeRecord, Proof, issue};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

struct OwnedDirectory(PathBuf);

impl Drop for OwnedDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    path: PathBuf,
    first: SqlitePool,
    second: SqlitePool,
    _directory: OwnedDirectory,
}

impl Fixture {
    async fn new(name: &str) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "shared-auth-sqlite-{name}-{}",
            random_hex().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        let directory = OwnedDirectory(directory);
        let path = directory.0.join("auth.sqlite3");
        let first = connect(&path).await;
        initialize(&first).await.unwrap();
        let second = connect(&path).await;
        Self {
            path,
            first,
            second,
            _directory: directory,
        }
    }

    async fn reopen(&self) -> SqlitePool {
        connect(&self.path).await
    }
}

async fn connect(path: &Path) -> SqlitePool {
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
        .unwrap()
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap()
}

fn keys() -> ChallengeKeys {
    ChallengeKeys::new(&[42; 32]).unwrap()
}

async fn prepared(
    fixture: &Fixture,
    lifetime: Duration,
) -> (
    ChallengeRecord,
    passwordless_auth::DeliverySecrets,
    SessionBearer,
) {
    let now = now_unix_seconds();
    let (record, secrets) = issue(
        &keys(),
        ChallengePolicy::new(lifetime, 12).unwrap(),
        "app-a",
        "principal-a",
        "sign-in",
        now,
    )
    .unwrap();
    insert_challenge(&fixture.first, &record).await.unwrap();
    let session = create_browser_session(&fixture.first, "app-a", "principal-a", true, now + 600)
        .await
        .unwrap();
    (record, secrets, session)
}

fn request<'a>(
    record: &'a ChallengeRecord,
    proof: Proof<'a>,
    session: &'a SessionBearer,
) -> RedeemRequest<'a> {
    RedeemRequest {
        app: "app-a",
        purpose: "sign-in",
        challenge_id: record.identifier(),
        proof,
        current_session_token: session.token(),
        requested_session_expires_at: now_unix_seconds() + 600,
    }
}

async fn counts(pool: &SqlitePool, record: &ChallengeRecord) -> (i64, i64, i64) {
    let consumed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM passwordless_challenges WHERE identifier = ? AND consumed_at IS NOT NULL",
    )
    .bind(record.identifier())
    .fetch_one(pool)
    .await
    .unwrap();
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM browser_sessions WHERE app = 'app-a' AND retired_at IS NULL",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let causes: i64 = sqlx::query_scalar("SELECT count(*) FROM authentication_causes")
        .fetch_one(pool)
        .await
        .unwrap();
    (consumed, active, causes)
}
