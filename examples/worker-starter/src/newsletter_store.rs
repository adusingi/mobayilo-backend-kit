//! The D1 adapter for the statements of `newsletter::sql`: the subscribe
//! (one statement), the confirm (one D1 batch of two statements), the
//! unsubscribe (one statement) and the prune of the cron trigger.

use newsletter::sql::{self, ConfirmDecision, Statement, Subscribe, SubscribeDecision, Value};
use serde::de::IgnoredAny;
use worker::js_sys::Uint8Array;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Result};

/// The fourth D1 migration: the table of `newsletter`.
const MIGRATION: &str = include_str!("../migrations/0004_newsletter.sql");

/// The build fails when the migration no longer ends with the crate's
/// schema: a new schema of `newsletter` needs a new migration file.
const MIGRATION_MATCHES_CRATE: () = assert!(crate::store::ends_with(MIGRATION, sql::SCHEMA));
const _: () = MIGRATION_MATCHES_CRATE;

/// Binds one statement of `newsletter::sql` (newsletter README, "The D1
/// adapter"): every integer is below 2^53, so a JavaScript number holds it.
fn prepare(db: &D1Database, statement: &Statement<'_>) -> Result<D1PreparedStatement> {
    let values: Vec<JsValue> = statement
        .params()
        .iter()
        .map(|value| match *value {
            Value::Null => JsValue::NULL,
            Value::Integer(n) => JsValue::from_f64(n as f64),
            Value::Text(text) => JsValue::from_str(text),
            Value::Blob(bytes) => Uint8Array::from(&bytes[..]).into(),
        })
        .collect();
    db.prepare(statement.sql()).bind(&values)
}

/// The number of rows that one statement returned.
async fn row_count(db: &D1Database, statement: &Statement<'_>) -> Result<usize> {
    let rows = prepare(db, statement)?
        .all()
        .await?
        .results::<IgnoredAny>()?;
    Ok(rows.len())
}

/// Runs the subscribe as ONE statement and gives the decision. Any storage
/// error is `Unavailable`: no email without a stored row.
pub async fn subscribe(db: &D1Database, subscribe: Subscribe<'_>) -> SubscribeDecision {
    let rows = row_count(db, &subscribe.statement()).await.map_err(|_| ());
    subscribe.decide(rows)
}

/// Runs the two statements of the confirm as ONE D1 batch (one
/// transaction) and gives the decision from the rows of each.
pub async fn confirm(db: &D1Database, confirm: &sql::Confirm<'_>) -> ConfirmDecision {
    let counts = batch_counts(db, &confirm.statements()).await;
    confirm.decide(counts.as_deref().map_err(|_| ()))
}

/// The number of rows of each statement of one batch, in order.
async fn batch_counts(
    db: &D1Database,
    statements: &[Statement<'_>],
) -> std::result::Result<Vec<usize>, ()> {
    let prepared = statements
        .iter()
        .map(|statement| prepare(db, statement))
        .collect::<Result<Vec<_>>>()
        .map_err(|_| ())?;
    let results = db.batch(prepared).await.map_err(|_| ())?;
    results
        .iter()
        .map(|result| {
            result
                .results::<IgnoredAny>()
                .map(|rows| rows.len())
                .map_err(|_| ())
        })
        .collect()
}

/// Runs one statement for its effect only: the unsubscribe and the prune.
pub async fn run(db: &D1Database, statement: &Statement<'_>) -> Result<()> {
    prepare(db, statement)?.run().await.map(|_| ())
}
