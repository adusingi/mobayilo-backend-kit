//! Tests against a real SQLite file with two independent connections, so
//! requests interleave between units as on D1.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod aliases;
mod care;
mod comeback;
mod consent;
mod flows;
mod limits;
mod links;
mod plans;
mod races;

use crate::{confirm, execute, initialize, subscribe};
use newsletter::sql::{
    self, ConfirmDecision, ConfirmPageDecision, ConfirmPolicy, SubscribeDecision,
    UnsubscribeDecision,
};
use newsletter::{ConfirmLink, Consent, NewsletterKeys, Subscription, UnsubscribeLink};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const NOW: i64 = 1_766_000_000;
const LIST: &str = "news";
const PAGE: &str = "https://example.com/newsletter/unsubscribe";

static KEYS: LazyLock<NewsletterKeys> = LazyLock::new(|| NewsletterKeys::new(&[7; 32]).unwrap());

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
            "newsletter-sqlite-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir(&directory).unwrap();
        let directory = OwnedDirectory(directory);
        let path = directory.0.join("newsletter.sqlite3");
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

/// A subscribe of `address` with `name` at `now`; the token text when the
/// confirmation email must go out.
async fn sign_up(pool: &SqlitePool, address: &str, name: Option<&str>, now: i64) -> Option<String> {
    sign_up_to(pool, LIST, address, name, now).await
}

async fn sign_up_to(
    pool: &SqlitePool,
    list: &str,
    address: &str,
    name: Option<&str>,
    now: i64,
) -> Option<String> {
    let request = Subscription::new(list, address, name, "footer").unwrap();
    match subscribe(pool, sql::subscribe(&KEYS, &request, now).unwrap()).await {
        SubscribeDecision::SendConfirmation(token) => Some(token.as_hex()),
        SubscribeDecision::NothingToSend => None,
        SubscribeDecision::Unavailable => panic!("storage failed"),
    }
}

/// The `POST` of the confirm page for `token` at `now`, with no name and
/// the consent version `2026-12-v1`.
async fn confirm_post(pool: &SqlitePool, token: &str, now: i64) -> ConfirmDecision {
    let consent = Consent::new(None, "2026-12-v1").unwrap();
    confirm_as(pool, token, &consent, now).await
}

/// The `POST` of the confirm page for `token` at `now`, with `consent`.
async fn confirm_as(
    pool: &SqlitePool,
    token: &str,
    consent: &Consent,
    now: i64,
) -> ConfirmDecision {
    let link = ConfirmLink::read(&format!("t={token}")).unwrap();
    let policy = ConfirmPolicy::DEFAULT;
    let batch = sql::confirm(&KEYS, LIST, &link, consent, "POST", policy, now).unwrap();
    confirm(pool, &batch).await
}

/// The `GET` of the confirm page for `token` at `now`.
async fn confirm_get(pool: &SqlitePool, token: &str, now: i64) -> ConfirmPageDecision {
    let link = ConfirmLink::read(&format!("t={token}")).unwrap();
    let page = sql::confirm_page(&KEYS, LIST, &link, ConfirmPolicy::DEFAULT, now).unwrap();
    crate::confirm_page(pool, &page).await
}

/// The query of the unsubscribe link of `id`.
fn unsubscribe_query(id: i64) -> String {
    let url = KEYS.unsubscribe_url(LIST, id, PAGE).unwrap();
    url.split_once('?').unwrap().1.to_owned()
}

/// The `POST` of an unsubscribe link at `now`.
async fn unsubscribe_post(pool: &SqlitePool, query: &str, now: i64) -> UnsubscribeDecision {
    let link = UnsubscribeLink::read(&KEYS, LIST, query).unwrap();
    crate::unsubscribe(pool, &sql::unsubscribe(&link, "POST", now).unwrap()).await
}

/// `(id, state, name)` of `address` in the list.
async fn row(pool: &SqlitePool, address: &str) -> Option<(i64, String, Option<String>)> {
    sqlx::query_as(
        "SELECT id, state, name FROM newsletter_subscribers WHERE list = ?1 AND address = ?2",
    )
    .bind(LIST)
    .bind(address)
    .fetch_optional(pool)
    .await
    .unwrap()
}

/// The rows written by this connection since it opened.
async fn changes(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT total_changes()")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Every column of every row, as text: equal snapshots mean equal tables.
async fn snapshot(pool: &SqlitePool) -> String {
    sqlx::query_scalar(
        "SELECT coalesce(group_concat(quote(id) || quote(list) || quote(address) || quote(mailbox) || quote(name) \
         || quote(state) || quote(consent) || quote(source) || quote(token_digest) \
         || quote(token_at) || quote(sent_at_1) || quote(sent_at_2) || quote(sent_at_3) \
         || quote(created_at) || quote(confirmed_at) || quote(unsubscribed_at), ';'), '') \
         FROM (SELECT * FROM newsletter_subscribers ORDER BY id)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}
