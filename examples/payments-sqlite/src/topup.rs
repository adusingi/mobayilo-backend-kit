//! The reference top-up webhook handler: what a Worker does with D1.

use crate::{StorageError, run, run_batch};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};
use stripe_protocol::{Answer, Ownership, SessionLookup, SupportedVersion, verify_topup_event};
use topup_payments::PurchaseRecord;
use topup_payments::sql::{self, Plan, plan_event, plan_lookup};

/// One ledger entry that a batch wrote: positive units are a credit,
/// negative units a reversal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerEntry {
    /// The host's target (account) id.
    pub target_id: String,
    /// The product code.
    pub product_code: String,
    /// The change in units.
    pub units: i64,
}

/// The answer to Stripe and the ledger entries of one delivery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebhookResult {
    /// How the endpoint answers.
    pub answer: Answer,
    /// The ledger entries the delivery wrote (empty when nothing changed).
    pub ledger: Vec<LedgerEntry>,
}

fn ledger(rows: Option<&Vec<SqliteRow>>) -> Vec<LedgerEntry> {
    rows.into_iter()
        .flatten()
        .filter_map(|row| {
            Some(LedgerEntry {
                target_id: row.try_get("target_id").ok()?,
                product_code: row.try_get("product_code").ok()?,
                units: row.try_get("units").ok()?,
            })
        })
        .collect()
}

/// Handles one webhook delivery: verify, plan, run ONE batch, answer.
pub async fn handle_topup_webhook(
    pool: &SqlitePool,
    raw: &[u8],
    signature_header: &str,
    secrets: &[&[u8]],
    ownership: Ownership<'_>,
    now: i64,
) -> WebhookResult {
    let nothing = |answer| WebhookResult {
        answer,
        ledger: Vec::new(),
    };
    let version = SupportedVersion::Checkout2024_06_20;
    let event = match verify_topup_event(raw, signature_header, secrets, now, version, ownership) {
        Ok(event) => event,
        Err(error) => return nothing(error.answer()),
    };
    let batch = match plan_event(&event, now) {
        Ok(Plan::Ignore(_)) => return nothing(Answer::Accept),
        Ok(Plan::Store(batch)) => batch,
        Err(error) => return nothing(error.answer()),
    };
    match run_batch(pool, batch.statements()).await {
        Ok(results) => WebhookResult {
            answer: Answer::Accept,
            ledger: ledger(results.last()),
        },
        Err(StorageError::Unavailable) => nothing(Answer::Retry),
    }
}

/// Stores the host's own session lookup (or creation answer) as ONE batch.
pub async fn apply_session_lookup(
    pool: &SqlitePool,
    lookup: &SessionLookup,
    now: i64,
) -> Result<Vec<LedgerEntry>, StorageError> {
    let batch = plan_lookup(lookup, now).map_err(|_| StorageError::Unavailable)?;
    let results = run_batch(pool, batch.statements()).await?;
    Ok(ledger(results.last()))
}

/// Stores a prepared purchase (one unit) before its request is sent.
pub async fn insert_purchase(
    pool: &SqlitePool,
    record: &PurchaseRecord,
) -> Result<(), StorageError> {
    run(pool, &sql::insert_purchase(record)).await.map(|_| ())
}

/// The balance of a target in a product.
pub async fn balance(pool: &SqlitePool, target_id: &str, product_code: &str) -> i64 {
    run(pool, &sql::select_balance(target_id, product_code))
        .await
        .ok()
        .and_then(|rows| rows.first().and_then(|row| row.try_get("balance").ok()))
        .unwrap_or(0)
}
