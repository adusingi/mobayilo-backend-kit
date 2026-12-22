//! Tests against a real SQLite file with two independent connections, so
//! requests interleave between units as on D1.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod limits;
mod plans;
mod races;
mod replays;

use crate::{initialize, record};
use forms::sql::{self, DailyLimits, SendDecision};
use forms::{Accepted, Field, Form, FormKeys, STAMP_FIELD, StampPolicy};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const NOW: i64 = 1_766_000_000;

const CONTACT: Form = Form::new("contact", &[Field::text("message", "Message").required()]);

static KEYS: LazyLock<FormKeys> = LazyLock::new(|| FormKeys::new(&[7; 32]).unwrap());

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
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "forms-sqlite-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir(&directory).unwrap();
        let directory = OwnedDirectory(directory);
        let path = directory.0.join("forms.sqlite3");
        let first = connect(&path).await;
        initialize(&first).await.unwrap();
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

/// A send of the contact form with a new stamp made 10 s before `now`.
fn accepted(now: i64) -> Accepted {
    let stamp = KEYS.stamp(&CONTACT, now - 10).unwrap();
    let mut body = form_body(stamp.as_str());
    body.push_str("&message=Hello");
    CONTACT
        .receive(&KEYS, body.as_bytes(), now, StampPolicy::DEFAULT)
        .unwrap()
        .unwrap()
}

fn form_body(stamp: &str) -> String {
    let mut out = String::from(STAMP_FIELD);
    out.push('=');
    out.push_str(stamp);
    out
}

/// Records `sent` from `client` in `network` at `now` with `limits`.
async fn send(
    pool: &SqlitePool,
    sent: &Accepted,
    client: u32,
    network: u32,
    limits: DailyLimits,
    now: i64,
) -> SendDecision {
    let (client, network) = (format!("client:{client}"), format!("network:{network}"));
    let statement = sql::record(&KEYS, sent, &client, &network, limits, now).unwrap();
    record(pool, &statement).await
}

async fn rows(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM form_sends")
        .fetch_one(pool)
        .await
        .unwrap()
}
