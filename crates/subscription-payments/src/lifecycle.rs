//! Step 3 of a subscription webhook: a pure decision that compares the
//! verified event and the fresh subscription with the host's own row.

use crate::fields::valid_time;
use crate::sql::{SubscriptionBatch, apply_subscription};
use crate::{Error, FetchedSubscription, VerifiedLifecycleEvent};

/// The host's own customer row, loaded by [`VerifiedLifecycleEvent::customer_id`]
/// (statement [`crate::sql::SELECT_CUSTOMER`]).
#[derive(Clone, Copy, Debug)]
pub struct CustomerBinding<'a> {
    /// The customer (`cus_...`).
    pub customer_id: &'a str,
    /// The host's user of that customer.
    pub user_id: &'a str,
    /// The mode the customer was created in.
    pub livemode: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Why an event of this application changes nothing. Answer 2xx.
pub enum LifecycleIgnore {
    /// No customer row: for example another environment that shares the
    /// Stripe account and the marker, or a customer this host never made.
    UnknownCustomer,
    /// The subscription moved to a price the host does not sell (not in
    /// `known_prices`). A terminal state is still applied. Log it: the
    /// owner may have added a price without configuring it.
    UnknownPrice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// The fresh subscription contradicts the host's customer row. Nothing is
/// stored; answer 2xx and alert the operator.
pub enum Mismatch {
    /// The subscription's customer differs from the row.
    Customer,
    /// `metadata[user_id]` differs from the row's user.
    User,
    /// Live mode differs from the row.
    Mode,
}

/// The decision for one subscription event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleOutcome {
    /// Answer 2xx; store nothing.
    Ignore(LifecycleIgnore),
    /// Answer 2xx; store nothing; alert the operator.
    Review(Mismatch),
    /// Run this batch (one D1 `batch`), then answer 2xx (5xx if storage
    /// fails). See [`SubscriptionBatch`] for what it returns.
    Apply(SubscriptionBatch),
}

/// Decides what one verified event changes.
///
/// `event` comes from [`crate::verify_subscription_event`]; `binding` is the
/// host's customer row for `event.customer_id()` (`None` if it has none);
/// `fresh` is Stripe's current state, fetched after the event arrived with
/// [`crate::subscription_lookup_request`]; `known_prices` are the prices the
/// application sells; `now` is the host's time, recorded as the fetch time.
///
/// The fresh state is stored, never the event's snapshot, and the SQL keeps
/// a terminal state final, so an old or repeated event cannot restore
/// access after a cancellation.
pub fn decide_lifecycle(
    event: &VerifiedLifecycleEvent,
    binding: Option<CustomerBinding<'_>>,
    fresh: &FetchedSubscription,
    known_prices: &[&str],
    now: i64,
) -> Result<LifecycleOutcome, Error> {
    let fact = fresh.fact();
    if !valid_time(now) || fact.subscription_id() != event.subscription_id() {
        return Err(Error::InvalidInput);
    }
    let Some(binding) = binding else {
        return Ok(LifecycleOutcome::Ignore(LifecycleIgnore::UnknownCustomer));
    };
    if binding.customer_id != event.customer_id() {
        return Err(Error::InvalidInput);
    }
    let mismatch = if fact.customer_id() != binding.customer_id {
        Some(Mismatch::Customer)
    } else if fact.user_id() != binding.user_id {
        Some(Mismatch::User)
    } else if fact.livemode() != binding.livemode || event.livemode() != binding.livemode {
        Some(Mismatch::Mode)
    } else {
        None
    };
    if let Some(mismatch) = mismatch {
        return Ok(LifecycleOutcome::Review(mismatch));
    }
    if !fact.status().terminal() && !known_prices.contains(&fact.price_id()) {
        return Ok(LifecycleOutcome::Ignore(LifecycleIgnore::UnknownPrice));
    }
    Ok(LifecycleOutcome::Apply(apply_subscription(fact, now)))
}
