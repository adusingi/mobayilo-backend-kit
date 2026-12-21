//! Prune statements for rows that exactly-once credit no longer needs
//! (finding R-N4). Run them from a cron trigger, as ONE batch.
//!
//! Money records are never pruned (finding P-M1): a refund, dispute or
//! failed-refund row that no purchase holds yet can belong to an own
//! payment that a late lookup binds, at any age. It cannot be told apart
//! from a row of another application on the same Stripe account, so every
//! such row is kept; the storage cost is small.

use super::plan::Batch;
use crate::Error;
use crate::purchase::valid_time;
use stripe_protocol::sql::Statement;

/// The shortest age of a pruned receipt: 30 days, ten times Stripe's
/// retry window, so the audit trail of a delivery outlives its retries.
pub const PRUNE_MIN_AGE_SECONDS: i64 = 30 * 24 * 60 * 60;

/// Deletes audit receipts received before `?1`, except those an operator
/// must look at ([`super::SELECT_RECEIPT_REVIEW`]). Exactly-once does not
/// depend on receipts: the guards are on the purchase row.
pub const PRUNE_RECEIPTS: &str = "DELETE FROM topup_receipts WHERE received_at < ?1 \
AND digest_conflict = 0 AND (purchase_id IS NULL OR EXISTS \
(SELECT 1 FROM topup_purchases AS p WHERE p.purchase_id = topup_receipts.purchase_id))";

/// The prune batch: [`PRUNE_RECEIPTS`] for receipts older than
/// `older_than_seconds` (at least [`PRUNE_MIN_AGE_SECONDS`]) at `now`.
/// Purchases, the ledger and every refund, dispute and failed-refund row
/// are kept.
pub fn prune(now: i64, older_than_seconds: i64) -> Result<Batch, Error> {
    valid_time(now)?;
    if older_than_seconds < PRUNE_MIN_AGE_SECONDS {
        return Err(Error::InvalidInput);
    }
    let cutoff = now.saturating_sub(older_than_seconds);
    Ok(Batch {
        statements: vec![Statement::new(PRUNE_RECEIPTS, vec![cutoff.into()])],
    })
}
