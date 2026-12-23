//! The D1 adapter for the statements of `newsletter::sql`: the subscribe
//! (one statement), the read of the confirm page (one statement), the
//! confirm and the unsubscribe (one D1 batch of two statements each), and
//! the prune of the cron trigger.

use newsletter::sql::{
    self, Confirm, ConfirmDecision, ConfirmPage, ConfirmPageDecision, Statement, Subscribe,
    SubscribeDecision, Unsubscribe, UnsubscribeDecision, Value,
};
use serde::Deserialize;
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

/// One row of `sql::CONFIRM_PAGE`.
#[derive(Deserialize)]
struct PageRow {
    confirmed: i64,
    name: Option<String>,
}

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

/// Runs the read of the confirm page (one statement, it writes nothing)
/// and gives the decision from its rows `(confirmed, name)`.
pub async fn confirm_page(db: &D1Database, page: &ConfirmPage<'_>) -> ConfirmPageDecision {
    let rows = read_page(db, &page.statement()).await.map_err(|_| ());
    page.decide(rows)
}

async fn read_page(
    db: &D1Database,
    statement: &Statement<'_>,
) -> Result<Vec<(i64, Option<String>)>> {
    let rows = prepare(db, statement)?.all().await?.results::<PageRow>()?;
    Ok(rows
        .into_iter()
        .map(|row| (row.confirmed, row.name))
        .collect())
}

/// Runs the two statements of the confirm as ONE D1 batch (one
/// transaction) and gives the decision from the rows of each.
pub async fn confirm(db: &D1Database, confirm: &Confirm<'_>) -> ConfirmDecision {
    let counts = batch_counts(db, &confirm.statements()).await;
    confirm.decide(counts.as_deref().map_err(|_| ()))
}

/// Runs the two statements of the unsubscribe as ONE D1 batch and gives
/// the decision from the rows of each.
pub async fn unsubscribe(db: &D1Database, unsubscribe: &Unsubscribe<'_>) -> UnsubscribeDecision {
    let counts = batch_counts(db, &unsubscribe.statements()).await;
    unsubscribe.decide(counts.as_deref().map_err(|_| ()))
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

/// Runs the prune of the cron trigger (one statement).
pub async fn prune(db: &D1Database, now: i64) -> Result<()> {
    let statement = sql::prune(now).map_err(|e| worker::Error::from(e.to_string()))?;
    prepare(db, &statement)?.run().await.map(|_| ())
}
