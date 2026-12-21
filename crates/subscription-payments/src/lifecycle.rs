//! Step 3 of a subscription webhook: a pure decision that compares the
//! verified event and the fresh subscription with the host's own row.

use crate::fields::valid_time;
use crate::sql::{SubscriptionBatch, apply_subscription};
use crate::{Error, FetchedSubscription, VerifiedLifecycleEvent};

/// The host's own customer row and the subscription's `revision`, loaded
/// in ONE statement ([`crate::sql::select_customer`]) BEFORE the fetch.
#[derive(Clone, Copy, Debug)]
pub struct CustomerBinding<'a> {
    /// The customer (`cus_...`).
    pub customer_id: &'a str,
    /// The host's user of that customer.
    pub user_id: &'a str,
    /// The mode the customer was created in.
    pub livemode: bool,
    /// The `revision` column of the same statement: the subscription row's
    /// write count when it was read, 0 when there was no row. It must be
    /// read before the fetch is sent; it orders the fetch against other
    /// writes without any clock (see [`crate::sql::UPSERT_SUBSCRIPTION`]).
    pub revision: i64,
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
/// `fresh` is Stripe's current state, fetched after that read with
/// [`crate::subscription_lookup_request`]; `known_prices` are the prices the
/// application sells; `now` is the host's time, stored for audit only.
///
/// The fresh state is stored, never the event's snapshot, and the SQL keeps
/// a terminal state final, so an old or repeated event cannot restore
/// access after a cancellation. Two fetches are ordered by facts, never by
/// `now` (see [`crate::sql::UPSERT_SUBSCRIPTION`]).
pub fn decide_lifecycle(
    event: &VerifiedLifecycleEvent,
    binding: Option<CustomerBinding<'_>>,
    fresh: &FetchedSubscription,
    known_prices: &[&str],
    now: i64,
) -> Result<LifecycleOutcome, Error> {
    if fresh.fact().subscription_id() != event.subscription_id() {
        return Err(Error::InvalidInput);
    }
    let Some(binding) = binding else {
        return Ok(LifecycleOutcome::Ignore(LifecycleIgnore::UnknownCustomer));
    };
    if binding.customer_id != event.customer_id() {
        return Err(Error::InvalidInput);
    }
    decide(binding, fresh, known_prices, now, Some(event.livemode()))
}

/// Decides a refresh: the host fetched a subscription without an event,
/// because [`crate::access`] answered `RefreshFirst` or a batch returned
/// `unsettled = 1`. Read `binding` ([`crate::sql::select_customer`] with
/// the subscription's customer and id) BEFORE the fetch, exactly as for
/// an event. A refresh that no other write interleaves settles the row.
pub fn decide_refresh(
    binding: CustomerBinding<'_>,
    fresh: &FetchedSubscription,
    known_prices: &[&str],
    now: i64,
) -> Result<LifecycleOutcome, Error> {
    decide(binding, fresh, known_prices, now, None)
}

fn decide(
    binding: CustomerBinding<'_>,
    fresh: &FetchedSubscription,
    known_prices: &[&str],
    now: i64,
    event_livemode: Option<bool>,
) -> Result<LifecycleOutcome, Error> {
    let fact = fresh.fact();
    if !valid_time(now) || binding.revision < 0 {
        return Err(Error::InvalidInput);
    }
    let mismatch = if fact.customer_id() != binding.customer_id {
        Some(Mismatch::Customer)
    } else if fact.user_id() != binding.user_id {
        Some(Mismatch::User)
    } else if fact.livemode() != binding.livemode
        || event_livemode.is_some_and(|livemode| livemode != binding.livemode)
    {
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
    Ok(LifecycleOutcome::Apply(apply_subscription(
        fact, binding, now,
    )))
}
