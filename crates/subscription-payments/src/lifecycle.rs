//! Step 3 of a subscription webhook: a pure decision that compares the
//! verified event and the fresh subscription with the host's own row.

use crate::fields::valid_time;
use crate::sql::{SubscriptionBatch, apply_subscription};
use crate::{
    CustomerBinding, Error, FetchedSubscription, SubscriptionFact, VerifiedLifecycleEvent,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Why an event of this application changes nothing. Answer 2xx.
pub enum LifecycleIgnore {
    /// No customer row ([`crate::sql::CustomerQuery::binding`] has no row
    /// to read): for example another environment that shares the Stripe
    /// account and the marker, or a customer this host never made. The
    /// host answers it without a fetch; [`decide_lifecycle`] never returns
    /// it.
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
/// `event` comes from [`crate::verify_subscription_event`]; `fresh` is
/// Stripe's current state, the answer to the
/// [`crate::subscription_lookup_request`] made from the host's customer
/// row for this event's customer and subscription (read before the
/// fetch); `known_prices` are the prices the application sells; `now` is
/// the host's time, stored for audit only.
///
/// The fresh state is stored, never the event's snapshot, and the SQL keeps
/// a terminal state final, so an old or repeated event cannot restore
/// access after a cancellation. Two fetches are ordered by facts, never by
/// `now` (see [`crate::sql::UPSERT_SUBSCRIPTION`]).
pub fn decide_lifecycle(
    event: &VerifiedLifecycleEvent,
    fresh: &FetchedSubscription,
    known_prices: &[&str],
    now: i64,
) -> Result<LifecycleOutcome, Error> {
    let binding = fresh.binding();
    if fresh.fact().subscription_id() != event.subscription_id()
        || binding.subscription_id() != event.subscription_id()
        || binding.customer_id() != event.customer_id()
    {
        return Err(Error::InvalidInput);
    }
    Ok(
        match decide(
            binding,
            fresh.fact(),
            known_prices,
            now,
            Some(event.livemode()),
        )? {
            Decision::Apply(batch) => LifecycleOutcome::Apply(batch),
            Decision::Mismatch(mismatch) => LifecycleOutcome::Review(mismatch),
            Decision::UnknownPrice => LifecycleOutcome::Ignore(LifecycleIgnore::UnknownPrice),
        },
    )
}

/// What the fact means for the bound row, for an event or a refresh.
pub(crate) enum Decision {
    Apply(SubscriptionBatch),
    Mismatch(Mismatch),
    UnknownPrice,
}

pub(crate) fn decide(
    binding: &CustomerBinding,
    fact: &SubscriptionFact,
    known_prices: &[&str],
    now: i64,
    event_livemode: Option<bool>,
) -> Result<Decision, Error> {
    if !valid_time(now) {
        return Err(Error::InvalidInput);
    }
    let mismatch = if fact.customer_id() != binding.customer_id() {
        Some(Mismatch::Customer)
    } else if fact.user_id() != binding.user_id() {
        Some(Mismatch::User)
    } else if fact.livemode() != binding.livemode()
        || event_livemode.is_some_and(|livemode| livemode != binding.livemode())
    {
        Some(Mismatch::Mode)
    } else {
        None
    };
    if let Some(mismatch) = mismatch {
        return Ok(Decision::Mismatch(mismatch));
    }
    if !fact.status().terminal() && !known_prices.contains(&fact.price_id()) {
        return Ok(Decision::UnknownPrice);
    }
    Ok(Decision::Apply(apply_subscription(fact, binding, now)))
}
