//! Durable, provider-neutral lifecycle contracts for one-time top-ups.
//!
//! The host owns authentication, account mapping, IDs, clocks, persistence,
//! transport, product prices and grants, secrets, and refund policy. This
//! module prepares the canonical Checkout request, controls safe retry, binds
//! verified provider facts, and presents one atomic adapter operation.//!
//! Modules: `purchase` prepares the durable row and chooses the next Checkout
//! action, `decision` binds a verified event to that row, `store` is the
//! atomic persistence seam.

use stripe_protocol::IDEMPOTENCY_WINDOW_SECONDS;

mod decision;
mod purchase;
mod store;

pub use decision::{
    AtomicDecision, EconomicClaim, Effect, Mismatch, Receipt, RecordReason, decide,
};
pub use purchase::{
    CheckoutAction, PreparePurchase, PurchaseRecord, PurchaseState, checkout_action,
    prepare_purchase,
};
pub use store::{ApplyError, AtomicStore, apply_atomically};

/// Do not send a creation retry during the final part of the provider's
/// documented minimum idempotency retention window.
pub const RETRY_MARGIN_SECONDS: i64 = 30;
/// Age of a purchase after which a lost creation response is no longer retried
/// with the same idempotency key; the purchase must be reconciled instead.
pub const SAFE_RETRY_SECONDS: i64 = IDEMPOTENCY_WINDOW_SECONDS - RETRY_MARGIN_SECONDS;
/// Upper bound used to reject overflowing or nonsensical host timestamps.
pub const MAX_EPOCH_SECONDS: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Fixed error categories; no variant carries the rejected value.
pub enum Error {
    /// A host value failed validation (also every `stripe_protocol` error).
    InvalidInput,
    /// A timestamp is negative, above [`MAX_EPOCH_SECONDS`], or before the purchase.
    InvalidTime,
    /// A stored purchase row or its canonical request is inconsistent.
    InvalidCanonicalRequest,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}

impl From<stripe_protocol::Error> for Error {
    fn from(_: stripe_protocol::Error) -> Self {
        Self::InvalidInput
    }
}
