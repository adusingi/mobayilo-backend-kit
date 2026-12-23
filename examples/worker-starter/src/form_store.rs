//! The D1 adapter for the statements of `forms::sql`: the record of one
//! send of the contact form or of the newsletter form (one D1 batch of two
//! statements, with the daily limits) and the prune.

use forms::sql::{self, Record, SendDecision, Statement, Value};
use serde::de::IgnoredAny;
use worker::js_sys::Uint8Array;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Result};

/// The third D1 migration: the table of `forms`.
const MIGRATION: &str = include_str!("../migrations/0003_form_sends.sql");

/// The build fails when the migration no longer ends with the crate's
/// schema: a new schema of `forms` needs a new migration file.
const MIGRATION_MATCHES_CRATE: () = assert!(crate::store::ends_with(MIGRATION, sql::SCHEMA));
const _: () = MIGRATION_MATCHES_CRATE;

/// Binds one statement of `forms::sql`.
fn prepare(db: &D1Database, statement: &Statement) -> Result<D1PreparedStatement> {
    let values: Vec<JsValue> = statement
        .params()
        .iter()
        .map(|value| match value {
            Value::Integer(n) => JsValue::from_f64(*n as f64),
            Value::Text(text) => JsValue::from_str(text),
            Value::Blob(bytes) => Uint8Array::from(&bytes[..]).into(),
        })
        .collect();
    db.prepare(statement.sql()).bind(&values)
}

/// Runs the two statements of the record as ONE D1 batch (one
/// transaction) and gives the decision from the rows of each. Any storage
/// error is `Unavailable`: no mail without a count.
pub async fn record(db: &D1Database, record: &Record) -> SendDecision {
    record.decide(
        batch_rows(db, record.statements())
            .await
            .as_deref()
            .map_err(|_| ()),
    )
}

/// The number of rows of each statement of one batch, in order.
async fn batch_rows(
    db: &D1Database,
    statements: &[Statement],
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

/// Binds the prune statement for the cron batch.
pub fn prune(db: &D1Database, statement: &Statement) -> Result<D1PreparedStatement> {
    prepare(db, statement)
}
