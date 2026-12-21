//! Runtime-neutral monthly-subscription checkout and lifecycle decisions.
//!
//! Hosts own transport, credentials, clocks, their database driver, beta
//! grants, identifiers, prices and trial duration. This crate pins
//! subscription facts to Stripe `2026-08-26.dahlia`. Since
//! `2025-03-31.basil` the billing period end is on the subscription item
//! rather than the subscription, and since `2025-09-30.clover` subscriptions
//! made by Checkout use flexible billing mode. One monthly price with
//! quantity one reads the same facts in either mode.
//!
//! A webhook is handled in three steps: [`verify_subscription_event`]
//! (signature and ids, nothing from the database), the host's own customer
//! row ([`sql::select_customer`], read into a [`CustomerBinding`]) and a
//! fresh [`FetchedSubscription`] from the lookup made from that binding,
//! then the pure [`decide_lifecycle`], whose batch is the [`sql`]
//! contract. [`decide_refresh`] does the same without an event.
//!
//! Modules: `fact` parses subscription objects, `binding` reads the
//! customer row and makes the lookup, `lookup` reads the answers to the
//! host's own requests, `event` verifies webhooks, `lifecycle` decides,
//! `refresh` decides a refresh, `access` is the access rule, `requests`
//! builds provider requests, `checkout` plans the customer and Checkout
//! steps, [`sql`] stores state.

use stripe_protocol::{Answer, IDEMPOTENCY_WINDOW_SECONDS, SupportedVersion};

mod access;
mod binding;
mod checkout;
mod event;
mod fact;
mod fields;
mod lifecycle;
mod lookup;
mod refresh;
mod requests;
pub mod sql;

pub use access::{
    Access, MAX_PAST_DUE_GRACE_DAYS, PAST_DUE_RECHECK_SECONDS, PastDuePolicy, StoredSubscription,
    access, duplicates,
};
pub use binding::{CustomerBinding, PendingLookup, subscription_lookup_request};
pub use checkout::{
    CheckoutAction, CheckoutAttempt, CheckoutPlan, CheckoutSessionFact, CompleteHistory,
    CustomerAction, SessionStatus, plan_checkout, plan_customer,
};
pub use event::{
    Ignored, SUBSCRIPTION_EVENTS, SubscriptionEvent, VerifiedLifecycleEvent,
    verify_subscription_event,
};
pub use fact::{Status, SubscriptionFact};
pub use lifecycle::{LifecycleIgnore, LifecycleOutcome, Mismatch, decide_lifecycle};
pub use lookup::{
    FetchedSubscription, SubscriptionPage, parse_subscription_from_own_stripe_call,
    parse_subscription_page_from_own_stripe_call, subscription_list_request,
};
pub use refresh::{HoldReason, RefreshOutcome, decide_refresh};
pub use requests::{
    CheckoutRequest, CustomerRequest, PortalRequest, checkout_request, customer_request,
    portal_request,
};

/// The only Stripe API version this crate reads and writes: `2026-08-26.dahlia`.
/// Create the webhook endpoint with this version (see the README).
pub const VERSION: SupportedVersion = SupportedVersion::Subscription2026_08_26Dahlia;
/// Age after which an unanswered Checkout attempt is reconciled instead of
/// resent, because Stripe may have dropped its idempotency key.
pub const OLD_ATTEMPT_RECONCILIATION_SECONDS: i64 = IDEMPOTENCY_WINDOW_SECONDS;
/// Upper bound for Unix timestamps (end of year 9999); larger values are rejected.
pub const MAX_EPOCH_SECONDS: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Fixed error categories; no variant carries the rejected value.
pub enum Error {
    /// A host value failed validation (also: no usable webhook secret).
    InvalidInput,
    /// The API version of a request is not [`VERSION`].
    InvalidVersion,
    /// The webhook signature, timestamp or header is wrong.
    Signature,
    /// A verified event of this application has a bad envelope: another API
    /// version, a bad id or time.
    InvalidEvent,
    /// A provider object of this application has the wrong shape, or is not
    /// the one the request named.
    InvalidProviderFact,
    /// A subscription of this application has a shape this crate does not
    /// support: another status, or (when it is not terminal) several items
    /// or a quantity other than one.
    Unsupported,
    /// The customer's subscription history is missing or not complete.
    IncompleteHistory,
    /// Stripe answered the host's own call with an error: a status other
    /// than 2xx, or a body that is not the object the request asks for
    /// (Stripe's error JSON). Temporary: retry later.
    ProviderAnswer,
}

impl Error {
    /// The webhook answer: [`Answer::Reject`] for a bad signature,
    /// [`Answer::Accept`] for [`Error::Unsupported`] (retrying cannot help;
    /// alert an operator), [`Answer::Retry`] for everything else.
    pub const fn answer(self) -> Answer {
        match self {
            Self::Signature => Answer::Reject,
            Self::Unsupported => Answer::Accept,
            _ => Answer::Retry,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for Error {}
