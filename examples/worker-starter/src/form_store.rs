//! The record of one send of the contact form or of the newsletter form
//! (one D1 batch of two statements of `forms::sql`, with the daily limits),
//! and the check of the migration.

use forms::sql::{self, Record, SendDecision};
use worker::D1Database;
use worker_host::d1;

/// The third D1 migration: the table of `forms`.
const MIGRATION: &str = include_str!("../migrations/0003_form_sends.sql");

/// The build fails when the migration no longer ends with the crate's
/// schema: a new schema of `forms` needs a new migration file.
const MIGRATION_MATCHES_CRATE: () = assert!(crate::store::ends_with(MIGRATION, sql::SCHEMA));
const _: () = MIGRATION_MATCHES_CRATE;

/// Runs the two statements of the record as ONE D1 batch (one
/// transaction) and gives the decision from the rows of each. Any storage
/// error is `Unavailable`: no mail without a count.
pub async fn record(db: &D1Database, record: &Record) -> SendDecision {
    let counts = d1::batch(db, record.statements())
        .await
        .and_then(|batch| batch.row_counts());
    record.decide(counts.as_deref().map_err(|_| ()))
}
