//! Runs the statements of `newsletter::sql` on D1: the subscribe
//! (one statement), the read of the confirm page (one statement), the
//! confirm and the unsubscribe (one D1 batch of two statements each), and
//! the prune of the cron trigger.

use newsletter::sql::{
    self, Confirm, ConfirmDecision, ConfirmPage, ConfirmPageDecision, Statement, Subscribe,
    SubscribeDecision, Unsubscribe, UnsubscribeDecision,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use worker::{D1Database, Result};
use worker_host::{Error, d1};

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

/// Runs the subscribe as ONE statement and gives the decision. Any storage
/// error is `Unavailable`: no email without a stored row.
pub async fn subscribe(db: &D1Database, subscribe: Subscribe<'_>) -> SubscribeDecision {
    let rows = d1::rows::<IgnoredAny>(db, &subscribe.statement()).await;
    subscribe.decide(rows.map(|rows| rows.len()).map_err(|_| ()))
}

/// Runs the read of the confirm page (one statement, it writes nothing)
/// and gives the decision from its rows `(confirmed, name)`.
pub async fn confirm_page(db: &D1Database, page: &ConfirmPage<'_>) -> ConfirmPageDecision {
    let rows = d1::rows::<PageRow>(db, &page.statement()).await;
    let rows = rows.map(|rows| {
        let pairs = rows.into_iter().map(|row| (row.confirmed, row.name));
        pairs.collect()
    });
    page.decide(rows.map_err(|_| ()))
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
) -> std::result::Result<Vec<usize>, Error> {
    d1::batch(db, statements).await?.row_counts()
}

/// Runs the prune of the cron trigger (one statement).
pub async fn prune(db: &D1Database, now: i64) -> Result<()> {
    let statement = sql::prune(now).map_err(|e| worker::Error::from(e.to_string()))?;
    d1::run(db, &statement).await?;
    Ok(())
}
