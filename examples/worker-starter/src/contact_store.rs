//! The D1 adapter for the statements of `forms::sql`: the record of one
//! contact send (one statement, one atomic unit) and the prune.

use forms::sql::{self, Record, SendDecision, Statement, Value};
use serde::Deserialize;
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

/// The column of the record statement.
#[derive(Deserialize)]
struct Replays {
    replays: i64,
}

/// Runs the record statement as one unit and gives the decision. Any
/// storage error is `Unavailable`: no mail without a count.
pub async fn record(db: &D1Database, record: &Record) -> SendDecision {
    let rows: Result<Vec<Replays>> = match prepare(db, record.statement()) {
        Ok(prepared) => match prepared.all().await {
            Ok(result) => result.results(),
            Err(error) => Err(error),
        },
        Err(error) => Err(error),
    };
    let replays: std::result::Result<Vec<i64>, ()> = rows
        .map(|rows| rows.into_iter().map(|row| row.replays).collect())
        .map_err(|_| ());
    sql::decide(replays.as_deref().map_err(|_| ()))
}

/// Binds the prune statement for the cron batch.
pub fn prune(db: &D1Database, statement: &Statement) -> Result<D1PreparedStatement> {
    prepare(db, statement)
}
