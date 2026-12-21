//! Async SQLx/SQLite reference for the storage contracts of the payment
//! crates.
//!
//! This is a deliberately concrete reference, not a storage trait or a
//! production adapter. It runs the statements of `topup_payments::sql` and
//! `subscription_payments::sql` on a real SQLite database the way a
//! Cloudflare Worker runs them on D1: there is no interactive transaction,
//! and every delivery is a sequence of atomic units (one statement, or one
//! `batch`). Its tests are the executable proof that a payment is credited
//! at most once and that a refund or dispute takes the credit back, under
//! repeated and concurrent deliveries.
//!
//! Modules: `store` binds statements and emulates a D1 `batch`; `topup` is
//! the reference webhook handler for top-ups; `subscription` the one for
//! subscriptions.

mod store;
mod subscription;
mod topup;

pub use store::{initialize, run, run_batch};
pub use subscription::{
    SubscriptionApp, SubscriptionWebhook, handle_subscription_event, refresh_subscription,
};
pub use topup::{
    LedgerEntry, WebhookResult, apply_session_lookup, balance, handle_topup_webhook,
    insert_purchase,
};

/// A database failure. The engine's text is not exposed: it can contain
/// values of the statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The database failed or was unreachable; nothing of the unit was written.
    Unavailable,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("payment storage is unavailable")
    }
}

impl std::error::Error for StorageError {}

#[cfg(test)]
mod tests;
