//! Tests against a real SQLite file with two independent connections.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod batch;
mod confirm_flow;
mod d1_link;
mod d1_model;
mod defaults;
mod guards;
mod limits;
mod lockout;
mod migration;
mod network;
mod plans;
mod policy_source;
mod races;
mod rations;
mod review;
mod rollback;
mod signout;

use crate::bearer::{now_unix_seconds, random_hex};
use crate::{
    ConfirmPage, IssueRequest, Issued, Presented, RedeemRequest, confirm_page, initialize,
    issue_challenge,
};
use passwordless_auth::{
    CONFIRM_COOKIE_PREFIX, ChallengeKeys, ChallengePolicy, SendLimits, SessionLifetime,
};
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

/// A session lifetime of ten minutes.
fn ten_minutes() -> SessionLifetime {
    SessionLifetime::new(Duration::from_secs(600)).unwrap()
}

fn keys() -> ChallengeKeys {
    ChallengeKeys::new(&[42; 32]).unwrap()
}

/// Issues a challenge for `principal` from a new browser (no previous
/// pending cookie), with generous send limits.
async fn ask(pool: &SqlitePool, principal: &str, policy: ChallengePolicy) -> Issued {
    issue_challenge(
        pool,
        &keys(),
        &IssueRequest {
            app: "app-a",
            principal,
            purpose: "sign-in",
            policy,
            limits: SendLimits::new(100, 100, 100, 100, 100, 100).unwrap(),
            address: principal,
            client: "client-1",
            network: "client-1",
            previous_pending_token: None,
            now: now_unix_seconds(),
        },
    )
    .await
    .ok()
    .unwrap()
}

/// A challenge with `lifetime` and 12 attempts for `principal-a`.
async fn prepared(fixture: &Fixture, lifetime: Duration) -> Issued {
    ask(
        &fixture.first,
        "principal-a",
        ChallengePolicy::new(lifetime, 12).unwrap(),
    )
    .await
}

/// The code of `issued`, from the browser that asked.
fn code<'a>(issued: &'a Issued, code: &'a str) -> RedeemRequest<'a> {
    with_browser(issued.pending.token(), code)
}

/// A code from the browser that holds `pending_token`.
fn with_browser<'a>(pending_token: &'a str, code: &'a str) -> RedeemRequest<'a> {
    RedeemRequest {
        app: "app-a",
        purpose: "sign-in",
        presented: Presented::Code {
            pending_token,
            code,
        },
        session_lifetime: ten_minutes(),
    }
}

/// Opens the confirm page of the link of `issued` (the `GET`).
async fn confirm(pool: &SqlitePool, issued: &Issued) -> ConfirmPage {
    let (id, token) = (issued.record.identifier(), issued.secrets.link_token());
    open_page(pool, id, token).await.unwrap()
}

/// The `GET` of the confirm page of the link `?id=<id>&token=<token>`.
async fn open_page(pool: &SqlitePool, id: &str, token: &str) -> Option<ConfirmPage> {
    let query = format!("?id={id}&token={token}");
    confirm_page(pool, "app-a", "sign-in", "GET", &query, now_unix_seconds()).await
}

/// The link of `issued`, posted from the confirm page `page` in the browser
/// that opened it: the cookie that the page set, and its form.
fn link<'a>(issued: &'a Issued, page: &'a ConfirmPage) -> RedeemRequest<'a> {
    let cookie = page.set_cookie.split(';').next().unwrap().to_owned();
    let body = form(
        issued,
        issued.secrets.link_token(),
        &page.principal,
        &page.nonce,
    );
    link_post(Some(cookie), body)
}

/// The confirm `POST` of the link of `issued`, with this shown principal,
/// this nonce in the confirm cookie (`""`: no cookie) and in the form.
fn posted<'a>(
    issued: &'a Issued,
    shown_principal: &'a str,
    cookie_nonce: &'a str,
    form_nonce: &'a str,
) -> RedeemRequest<'a> {
    let id = issued.record.identifier();
    let cookie = (!cookie_nonce.is_empty())
        .then(|| format!("theme=dark; {CONFIRM_COOKIE_PREFIX}{id}={cookie_nonce}"));
    let body = form(
        issued,
        issued.secrets.link_token(),
        shown_principal,
        form_nonce,
    );
    link_post(cookie, body)
}

/// The form body of a confirm `POST`, percent-encoded as a browser does.
fn form(issued: &Issued, token: &str, shown_principal: &str, nonce: &str) -> String {
    let encode = |value: &str| -> String {
        value
            .bytes()
            .map(|byte| match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                    char::from(byte).to_string()
                }
                _ => format!("%{byte:02X}"),
            })
            .collect()
    };
    let id = issued.record.identifier();
    let principal = encode(shown_principal);
    format!("id={id}&token={token}&principal={principal}&nonce={nonce}")
}

fn link_post<'a>(cookie_header: Option<String>, form_body: String) -> RedeemRequest<'a> {
    RedeemRequest {
        app: "app-a",
        purpose: "sign-in",
        presented: Presented::Link {
            method: "POST",
            cookie_header,
            form_body,
        },
        session_lifetime: ten_minutes(),
    }
}

/// A six-digit code that is not `right`.
fn wrong_code(right: &str, offset: u32) -> String {
    let right: u32 = right.parse().unwrap();
    format!("{:06}", (right + 1 + offset) % 1_000_000)
}

/// (consumed challenges with this id, active sessions, causes).
async fn counts(pool: &SqlitePool, issued: &Issued) -> (i64, i64, i64) {
    let consumed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM passwordless_challenges WHERE identifier = ? AND consumed_at IS NOT NULL",
    )
    .bind(issued.record.identifier())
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

/// The code attempt count of the challenge of `issued`.
async fn attempts(pool: &SqlitePool, issued: &Issued) -> i64 {
    column(
        pool,
        issued,
        "SELECT attempts FROM passwordless_challenges WHERE identifier = ?",
    )
    .await
}

/// The link attempt count of the challenge of `issued`.
async fn link_attempts(pool: &SqlitePool, issued: &Issued) -> i64 {
    column(
        pool,
        issued,
        "SELECT link_attempts FROM passwordless_challenges WHERE identifier = ?",
    )
    .await
}

async fn column(pool: &SqlitePool, issued: &Issued, query: &'static str) -> i64 {
    sqlx::query_scalar(query)
        .bind(issued.record.identifier())
        .fetch_one(pool)
        .await
        .unwrap()
}
