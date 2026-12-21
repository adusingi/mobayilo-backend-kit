//! Prune statements for rows that exactly-once credit no longer needs
//! (finding R-N4). Run them from a cron trigger, as ONE batch.

use super::plan::Batch;
use crate::Error;
use crate::purchase::valid_time;
use stripe_protocol::sql::Statement;

/// The shortest age of a pruned row: 30 days. A refund can arrive before
/// its completion (finding M1), and the completion can come up to a day
/// (session lifetime) plus three days (Stripe's retries) later; 30 days
/// leave a wide margin.
pub const PRUNE_MIN_AGE_SECONDS: i64 = 30 * 24 * 60 * 60;

/// Deletes audit receipts received before `?1`, except those an operator
/// must look at ([`super::SELECT_RECEIPT_REVIEW`]). Exactly-once does not
/// depend on receipts: the guards are on the purchase row.
pub const PRUNE_RECEIPTS: &str = "DELETE FROM topup_receipts WHERE received_at < ?1 \
AND digest_conflict = 0 AND (purchase_id IS NULL OR EXISTS \
(SELECT 1 FROM topup_purchases AS p WHERE p.purchase_id = topup_receipts.purchase_id))";

/// Deletes refund rows of PaymentIntents that no purchase holds (other
/// applications on the Stripe account), last changed before `?1`.
pub const PRUNE_FOREIGN_CHARGES: &str = "DELETE FROM topup_charges WHERE updated_at < ?1 \
AND NOT EXISTS (SELECT 1 FROM topup_purchases AS p \
WHERE p.payment_id = topup_charges.payment_id)";

/// Deletes dispute rows of PaymentIntents that no purchase holds, last
/// changed before `?1`.
pub const PRUNE_FOREIGN_DISPUTES: &str = "DELETE FROM topup_disputes WHERE updated_at < ?1 \
AND NOT EXISTS (SELECT 1 FROM topup_purchases AS p \
WHERE p.payment_id = topup_disputes.payment_id)";

/// Deletes failed-refund notices of PaymentIntents that no purchase holds,
/// received before `?1`.
pub const PRUNE_FOREIGN_REFUND_FAILURES: &str = "DELETE FROM topup_refund_failures \
WHERE received_at < ?1 AND NOT EXISTS (SELECT 1 FROM topup_purchases AS p \
WHERE p.payment_id = topup_refund_failures.payment_id)";

/// The prune batch: every statement above, for rows older than
/// `older_than_seconds` (at least [`PRUNE_MIN_AGE_SECONDS`]) at `now`.
/// Purchases, the ledger and every row of an own payment are kept.
pub fn prune(now: i64, older_than_seconds: i64) -> Result<Batch, Error> {
    valid_time(now)?;
    if older_than_seconds < PRUNE_MIN_AGE_SECONDS {
        return Err(Error::InvalidInput);
    }
    let cutoff = now.saturating_sub(older_than_seconds);
    let statements = [
        PRUNE_RECEIPTS,
        PRUNE_FOREIGN_CHARGES,
        PRUNE_FOREIGN_DISPUTES,
        PRUNE_FOREIGN_REFUND_FAILURES,
    ]
    .into_iter()
    .map(|sql| Statement::new(sql, vec![cutoff.into()]))
    .collect();
    Ok(Batch { statements })
}
