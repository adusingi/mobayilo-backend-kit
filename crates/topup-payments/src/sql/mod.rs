//! The storage contract for Cloudflare D1 and SQLite.
//!
//! The crate does no I/O. This module gives the schema ([`SCHEMA`]), every
//! statement as a documented constant, and functions that pair a statement
//! with its parameters in order. A host runs them with its own driver.
//!
//! The rules that make exactly-once credit hold without an interactive
//! transaction (D1 has none):
//!
//! - Every event becomes ONE [`Batch`]: on D1 one `batch()` call, on SQLite
//!   one transaction. A batch is atomic, and the host does not branch inside
//!   it, so deliveries can interleave only between batches.
//! - The guard is on the purchase row, not on the event id: `granted_units`
//!   is moved to the entitlement (view `topup_entitlements`) by one guarded
//!   `UPDATE`, and the ledger entry is keyed by `(purchase_id, seq)`. A
//!   Stripe retry, a second event type for the same payment and an API
//!   lookup therefore credit at most once, in any order and in parallel.
//! - Refunds and disputes are stored by PaymentIntent even before a
//!   purchase has bound it, and the entitlement reads them; so a refund that
//!   arrives before the completion withholds the credit (finding M1).
//! - The host never decides a credit itself: it reads the ledger entries
//!   that the last statement returns.
//!
//! - An operator releases a held credit (an unsupported refund or dispute
//!   shape) with [`release_charge_hold`], after checking the charge in
//!   Stripe; [`SELECT_HELD_PURCHASES`] lists the held purchases. The
//!   release is refused while a dispute of the payment is open; an
//!   operator closes a dispute that no readable event closed with
//!   [`resolve_dispute`] (P-L3).
//! - [`prune`] deletes old receipts; it never deletes a purchase, a
//!   ledger entry or a refund, dispute or failed-refund row (P-M1).
//!
//! The contract is for Cloudflare D1 and SQLite. PostgreSQL is not
//! supported in this release.
//!
//! Parameters are numbered (`?1`, `?2`, ...); each statement binds exactly
//! the highest number it uses.

mod plan;
mod prune;
mod review;
mod schema;
mod statements;

pub use plan::{Batch, Plan, insert_purchase, plan_event, plan_lookup, select_balance};
pub use prune::{PRUNE_MIN_AGE_SECONDS, PRUNE_RECEIPTS, prune};
pub use review::{
    ChargeReview, DisputeReview, RELEASE_CHARGE_HOLD, RESOLVE_DISPUTE, SELECT_HELD_PURCHASES,
    release_charge_hold, resolve_dispute,
};
pub use schema::SCHEMA;
pub use statements::{
    APPLY_SESSION, FLAG_PAYMENT, FLAG_SESSION_MISMATCH, INSERT_PURCHASE, MARK_UNSUPPORTED,
    RECORD_LEDGER, RECORD_RECEIPT, RECORD_REFUND_FAILURE, SELECT_BALANCE, SELECT_PURCHASE,
    SELECT_RECEIPT_REVIEW, SELECT_REVIEW, SETTLE, UPSERT_DISPUTE, UPSERT_REFUND,
};
pub use stripe_protocol::sql::{Statement, Value};
