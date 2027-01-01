//! Tests against a real SQLite file with two independent connections, so
//! requests interleave between units as on D1.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod import;
mod migration;
mod outcome;
mod permissions;
mod plans;
mod races;
mod replace;
mod schema;
mod scope;
mod touch;

use crate::{create_token, find, initialize};
use api_tokens::sql::{ActiveToken, CreateMode};
use api_tokens::{NewToken, Permissions, TokenFormat};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const APP: &str = "app-a";
const NOW: i64 = 1_766_000_000;
/// For the tests that are not about permissions.
static NONE: LazyLock<Permissions> = LazyLock::new(Permissions::default);

struct OwnedDirectory(PathBuf);

impl Drop for OwnedDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One SQLite file and two pools of one connection each.
struct Fixture {
    first: SqlitePool,
    second: SqlitePool,
    _directory: OwnedDirectory,
}

impl Fixture {
    async fn new(name: &str) -> Self {
        Self::with_schema(name, api_tokens::sql::SCHEMA).await
    }

    /// A database that this schema made.
    async fn with_schema(name: &str, schema: &'static str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "api-tokens-sqlite-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir(&directory).unwrap();
        let directory = OwnedDirectory(directory);
        let path = directory.0.join("tokens.sqlite3");
        let first = connect(&path).await;
        sqlx::raw_sql(schema).execute(&first).await.unwrap();
        let second = connect(&path).await;
        Self {
            first,
            second,
            _directory: directory,
        }
    }
}

async fn connect(path: &std::path::Path) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .busy_timeout(Duration::from_secs(5));
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap()
}

/// The format of the tests, with a neutral prefix.
fn format() -> &'static TokenFormat {
    static FORMAT: LazyLock<TokenFormat> = LazyLock::new(|| TokenFormat::new("app_live_").unwrap());
    &FORMAT
}

/// Creates a token for `principal` in `app` with `mode`; panics when the
/// limit refused it.
async fn made(pool: &SqlitePool, app: &str, principal: &str, mode: CreateMode) -> NewToken {
    create_token(pool, format(), app, principal, "CI", &NONE, mode, NOW)
        .await
        .unwrap()
        .unwrap()
        .1
}

/// The active token that `text` names in `app`, if any.
async fn active(pool: &SqlitePool, app: &str, text: &str) -> Option<ActiveToken> {
    find(pool, app, &format().parse(text).unwrap())
        .await
        .unwrap()
}

/// The number of active tokens of `principal` in `app`.
async fn active_count(pool: &SqlitePool, app: &str, principal: &str) -> usize {
    crate::list_tokens(pool, app, principal)
        .await
        .unwrap()
        .iter()
        .filter(|token| token.revoked_at.is_none())
        .count()
}
