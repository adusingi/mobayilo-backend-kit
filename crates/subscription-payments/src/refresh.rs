//! A refresh without an event: when [`crate::access`] answered
//! `RefreshFirst`, or a batch left the row unsettled (finding P-L2).
//!
//! Every refresh ends in a batch that says what the row is after it. When
//! Stripe's answer can be stored, the batch writes it. When it cannot (a
//! price the host does not sell, a contradiction with the customer row, a
//! shape this crate does not read), no further refresh can help until
//! something changes: the batch marks the row `held`, and [`crate::access`]
//! stops asking for refreshes of a held row. So a refresh that reads
//! Stripe's subscription costs at most one Stripe call per write of the
//! row. A refresh that fails (`Err`: the transport, or an error answer of
//! Stripe) writes nothing, and the row asks again at the next access
//! check: throttle failed refreshes in the host (finding F7b).

use crate::lifecycle::{Decision, decide};
use crate::lookup::read_answer;
use crate::sql::{SubscriptionBatch, hold_subscription};
use crate::{Error, Mismatch, PendingLookup};
use stripe_protocol::Ownership;

/// Why a refresh cannot settle the row. Alert an operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldReason {
    /// The subscription moved to a price that is not in `known_prices`.
    UnknownPrice,
    /// The subscription contradicts the host's customer row.
    Mismatch(Mismatch),
    /// The answer is a 2xx subscription object, but not one this crate can
    /// use: another shape or status, no marker, or another id. An error
    /// answer of Stripe is never this: it is an `Err`.
    Unreadable,
}

/// The decision of one refresh. Run the batch in both cases (one D1
/// `batch`); its second statement returns the row's `unsettled` and `held`
/// after it, its last the user's subscriptions that are not terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefreshOutcome {
    /// Stores Stripe's state. Unless another write committed between the
    /// read and the batch, the row is settled after it.
    Apply(SubscriptionBatch),
    /// Stripe's state cannot be stored: the batch marks the row `held`
    /// (only if no other write committed since the read). [`crate::access`]
    /// then reads the stored state and never asks for another refresh; the
    /// next write of the row clears the mark. Alert an operator.
    Hold(HoldReason, SubscriptionBatch),
}

/// Decides a refresh from Stripe's answer to `pending.request()`
/// ([`crate::subscription_lookup_request`], made from the binding that
/// [`crate::sql::select_customer`] read BEFORE the fetch, exactly as for
/// an event): its HTTP `status` and its body `raw`. `now` is the host's
/// time, for audit only.
///
/// `Err` means the answer is not a subscription object: a status other
/// than 2xx or Stripe's error JSON ([`Error::ProviderAnswer`], for example
/// a 429, a 5xx or a 401), a cut-off body, or wrong host input. Nothing is
/// written and the row keeps asking for a refresh: show a temporary error
/// and try again later, not in a loop. Only a 2xx subscription that cannot
/// be stored is a [`RefreshOutcome::Hold`] (finding F1).
pub fn decide_refresh(
    pending: &PendingLookup,
    status: u16,
    raw: &[u8],
    ownership: Ownership<'_>,
    known_prices: &[&str],
    now: i64,
) -> Result<RefreshOutcome, Error> {
    let binding = pending.binding();
    let hold = |reason| RefreshOutcome::Hold(reason, hold_subscription(binding));
    let Ok(fact) = read_answer(status, raw, pending, ownership)? else {
        return Ok(hold(HoldReason::Unreadable));
    };
    Ok(match decide(binding, &fact, known_prices, now, None)? {
        Decision::Apply(batch) => RefreshOutcome::Apply(batch),
        Decision::Mismatch(mismatch) => hold(HoldReason::Mismatch(mismatch)),
        Decision::UnknownPrice => hold(HoldReason::UnknownPrice),
    })
}
