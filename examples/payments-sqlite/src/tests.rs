//! Tests on real SQLite, modelled on Cloudflare D1: no interactive
//! transaction, each statement or batch is one atomic unit, and deliveries
//! interleave only between units. Payloads are synthetic and signed here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod binding;
mod endpoints;
mod exactly_once;
mod ordering;
mod past_due;
mod prune;
mod refunds;
mod subscriptions;
mod window;

use crate::{initialize, run, run_batch};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;
use stripe_protocol::sql::Statement;
use stripe_protocol::{Ownership, ReturnOrigin, SupportedVersion, verify_topup_event};
use topup_payments::sql::{self, Plan, plan_event};
use topup_payments::{PreparePurchase, PurchaseRecord, prepare_purchase};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_payments_sqlite_secret";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "example_app",
};
/// Units that the test purchase grants, for 500 minor units.
const UNITS: i64 = 100;

fn sign(raw: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET).unwrap();
    mac.update(format!("{NOW}.").as_bytes());
    mac.update(raw);
    let hex: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("t={NOW},v1={hex}")
}

fn event(id: &str, kind: &str, version: &str, object: Value) -> Vec<u8> {
    json!({"object": "event", "id": id, "api_version": version, "created": NOW,
        "livemode": false, "type": kind, "data": {"object": object}})
    .to_string()
    .into_bytes()
}

fn topup_event(id: &str, kind: &str, object: Value) -> Vec<u8> {
    event(id, kind, "2024-06-20", object)
}

/// A Checkout Session of the test purchase: `paid`, `pending` (complete,
/// unpaid), `open` or `expired`.
fn session(state: &str) -> Value {
    let (status, payment_status) = match state {
        "paid" => ("complete", "paid"),
        "pending" => ("complete", "unpaid"),
        "open" => ("open", "unpaid"),
        _ => ("expired", "unpaid"),
    };
    json!({"object": "checkout.session", "id": "cs_1", "mode": "payment",
        "metadata": {"purchase_id": "purchase_1", "application_owner": "example_app"},
        "client_reference_id": "target_1", "customer": null,
        "payment_intent": if state == "open" { Value::Null } else { json!("pi_1") },
        "amount_total": 500, "currency": "usd", "livemode": false,
        "status": status, "payment_status": payment_status, "url": null})
}

fn refund(refunded: i64) -> Value {
    json!({"object": "charge", "livemode": false, "paid": true, "captured": true,
        "amount": 500, "amount_captured": 500, "amount_refunded": refunded,
        "currency": "usd", "payment_intent": "pi_1"})
}

fn dispute(id: &str, status: &str) -> Value {
    json!({"object": "dispute", "id": id, "livemode": false, "amount": 500,
        "currency": "usd", "charge": "ch_1", "payment_intent": "pi_1", "status": status})
}

fn purchase() -> PurchaseRecord {
    prepare_purchase(PreparePurchase {
        purchase_id: "purchase_1",
        target_id: "target_1",
        customer_id: None,
        amount_minor: 500,
        currency: "usd",
        product_code: "credits",
        credit_units: UNITS,
        product_name: "Credit pack",
        created_at: NOW - 60,
        livemode: false,
        origin: ReturnOrigin::ProductionHttps("https://app.example"),
        success_path: "/checkout/done",
        cancel_path: "/checkout/cancel",
        ownership: OWNER,
        metadata: BTreeMap::new(),
    })
    .unwrap()
}

/// The batch of one signed webhook, as the Worker would plan it.
fn planned(raw: &[u8]) -> Vec<Statement> {
    let event = verify_topup_event(
        raw,
        &sign(raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        OWNER,
    )
    .unwrap();
    match plan_event(&event, NOW).unwrap() {
        Plan::Store(batch) => batch.into_statements(),
        Plan::Ignore(reason) => panic!("ignored: {reason:?}"),
    }
}

/// The batch of the host's own lookup of the session.
fn planned_lookup(object: &Value) -> Vec<Statement> {
    let request = stripe_protocol::session_lookup_request("cs_1").unwrap();
    let raw = object.to_string().into_bytes();
    let lookup =
        stripe_protocol::parse_session_from_own_stripe_call(&raw, &request, OWNER).unwrap();
    topup_payments::sql::plan_lookup(&lookup, NOW)
        .unwrap()
        .into_statements()
}

/// A file database with the given number of independent connections.
struct FileDb {
    pools: Vec<SqlitePool>,
    _directory: Directory,
}

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn file_db(connections: usize) -> FileDb {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).unwrap();
    let name: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let directory = Directory(std::env::temp_dir().join(format!("payments-sqlite-{name}")));
    std::fs::create_dir(&directory.0).unwrap();
    let path = directory.0.join("payments.sqlite3");
    let mut pools = Vec::new();
    for _ in 0..connections {
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
            .unwrap()
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(10));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        pools.push(pool);
    }
    prepare(&pools[0]).await;
    FileDb {
        pools,
        _directory: directory,
    }
}

/// An in-memory database with one connection, for many sequential orders.
async fn memory_db() -> SqlitePool {
    let options = SqliteConnectOptions::from_str("sqlite::memory:")
        .unwrap()
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    prepare(&pool).await;
    pool
}

async fn prepare(pool: &SqlitePool) {
    initialize(pool, sql::SCHEMA).await.unwrap();
    initialize(pool, subscription_payments::sql::SCHEMA)
        .await
        .unwrap();
    crate::insert_purchase(pool, &purchase()).await.unwrap();
}

/// One atomic unit of a delivery: a read of the row (which a host may do
/// first, for logging; it authorizes nothing) or the event's batch.
#[derive(Clone)]
enum Unit {
    Read,
    Batch(Vec<Statement>),
}

/// Every interleaving of deliveries made of `lengths[i]` units each.
fn interleavings(lengths: &[usize]) -> Vec<Vec<usize>> {
    if lengths.iter().all(|length| *length == 0) {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for (index, length) in lengths.iter().enumerate() {
        if *length == 0 {
            continue;
        }
        let mut rest = lengths.to_vec();
        rest[index] -= 1;
        for mut tail in interleavings(&rest) {
            tail.insert(0, index);
            all.push(tail);
        }
    }
    all
}

/// Runs the deliveries in every interleaving of their units, each on a
/// fresh database, and returns the final balance of each run after it
/// checked the ledger invariants.
async fn every_interleaving(deliveries: &[Vec<Unit>]) -> Vec<i64> {
    let lengths: Vec<usize> = deliveries.iter().map(Vec::len).collect();
    let mut balances = Vec::new();
    for order in interleavings(&lengths) {
        let pool = memory_db().await;
        let mut next = vec![0; deliveries.len()];
        for delivery in order {
            match &deliveries[delivery][next[delivery]] {
                Unit::Read => {
                    run(&pool, &statement(sql::SELECT_PURCHASE)).await.unwrap();
                }
                Unit::Batch(statements) => {
                    run_batch(&pool, statements).await.unwrap();
                }
            }
            next[delivery] += 1;
        }
        balances.push(check_ledger(&pool).await);
    }
    balances
}

fn statement(sql: &'static str) -> Statement {
    Statement::new(sql, vec!["purchase_1".into()])
}

/// Checks the invariants of the test purchase and returns its balance:
/// the ledger sum equals `granted_units`, the balance is between 0 and the
/// purchased units, and no prefix of the ledger ever exceeded them (never
/// credited twice, not even for a moment).
async fn check_ledger(pool: &SqlitePool) -> i64 {
    let granted: i64 =
        sqlx::query_scalar("SELECT granted_units FROM topup_purchases WHERE purchase_id = ?1")
            .bind("purchase_1")
            .fetch_one(pool)
            .await
            .unwrap();
    let rows = sqlx::query("SELECT units FROM topup_ledger WHERE purchase_id = ?1 ORDER BY seq")
        .bind("purchase_1")
        .fetch_all(pool)
        .await
        .unwrap();
    let mut running = 0;
    for row in rows {
        running += row.get::<i64, _>("units");
        assert!((0..=UNITS).contains(&running), "ledger prefix {running}");
    }
    assert_eq!(running, granted, "ledger sum equals granted_units");
    assert_eq!(crate::balance(pool, "target_1", "credits").await, granted);
    granted
}

async fn needs_review(pool: &SqlitePool) -> bool {
    let rows = run(pool, &Statement::new(sql::SELECT_REVIEW, Vec::new()))
        .await
        .unwrap();
    !rows.is_empty()
}
