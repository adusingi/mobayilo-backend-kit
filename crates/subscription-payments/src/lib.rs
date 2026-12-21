//! Runtime-neutral monthly-subscription checkout and lifecycle decisions.
//!
//! Hosts own transport, credentials, clocks, persistence, locks, access policy,
//! beta grants, identifiers, prices, trial duration, and provider pagination.
//! This crate pins subscription facts to Stripe `2026-08-26.dahlia`. Since
//! `2025-03-31.basil` the billing period end is on the subscription item rather
//! than the subscription, and since `2025-09-30.clover` subscriptions made by
//! Checkout use flexible billing mode. One monthly price with quantity one reads
//! the same facts in either mode.//!
//! Modules: `fact` parses subscription facts, `lifecycle` verifies webhooks and
//! chooses the current subscription, `requests` builds provider requests,
//! `checkout` plans the customer and Checkout steps.

use stripe_protocol::{IDEMPOTENCY_WINDOW_SECONDS, SupportedVersion};

mod checkout;
mod fact;
mod fields;
mod lifecycle;
mod requests;

pub use checkout::{
    CheckoutAction, CheckoutAttempt, CheckoutPlan, CheckoutSessionFact, CompleteHistory,
    CustomerAction, SessionStatus, plan_checkout, plan_customer,
};
pub use fact::{ExpectedSubscription, Status, SubscriptionFact, parse_authenticated_subscription};
pub use lifecycle::{
    CurrentState, LifecycleDecision, LifecycleEffect, LifecycleReason, Receipt,
    VerifiedLifecycleEvent, decide_lifecycle, verify_lifecycle_event,
};
pub use requests::{
    CheckoutRequest, CustomerRequest, PortalRequest, checkout_request, customer_request,
    portal_request,
};

/// The only Stripe API version this crate reads and writes: `2026-08-26.dahlia`.
pub const VERSION: SupportedVersion = SupportedVersion::Subscription2026_08_26Dahlia;
/// Age after which an unanswered Checkout attempt is reconciled instead of
/// resent, because Stripe may have dropped its idempotency key.
pub const OLD_ATTEMPT_RECONCILIATION_SECONDS: i64 = IDEMPOTENCY_WINDOW_SECONDS;
/// Upper bound for Unix timestamps (end of year 9999); larger values are rejected.
pub const MAX_EPOCH_SECONDS: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Fixed error categories; no variant carries the rejected value.
pub enum Error {
    /// A host value failed validation.
    InvalidInput,
    /// The API version is not [`VERSION`].
    InvalidVersion,
    /// Signature verification failed, or a recognized event has a bad id, time or
    /// mode.
    InvalidEvent,
    /// A provider object has the wrong shape, or does not match the expected
    /// customer, user, price or mode.
    InvalidProviderFact,
    /// The customer's subscription history is missing or not complete.
    IncompleteHistory,
    /// The "current" replacement subscription is the incoming one itself.
    MissingCurrentSubscription,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}
