//! The settlement of a row after a batch, and the hold of a row that a
//! refresh cannot settle (finding P-L2).

use super::{Statement, SubscriptionBatch};
use crate::CustomerBinding;

/// Marks a row `held`: a refresh read Stripe's state and could not store
/// it ([`crate::RefreshOutcome::Hold`]). Only if no write committed since
/// the binding was read (`revision` unchanged) and the row is not
/// terminal; a held row keeps its state, and every later write of
/// [`super::UPSERT_SUBSCRIPTION`] clears the mark. `?1` subscription id,
/// `?2` the `revision` read before the fetch.
pub const HOLD_SUBSCRIPTION: &str = "UPDATE subscriptions SET held = 1 \
WHERE subscription_id = ?1 AND revision = ?2 \
AND status NOT IN ('canceled', 'incomplete_expired')";

/// The row's settlement after the write of the same batch. `?1`
/// subscription id. Returns `unsettled` and `held`; no row when the
/// subscription has none.
pub const SELECT_SETTLEMENT: &str =
    "SELECT unsettled, held FROM subscriptions WHERE subscription_id = ?1";

/// The held rows, for an operator: a refresh could not store Stripe's
/// state (a price the host does not sell, a contradiction, a shape this
/// crate does not read). No parameter. Returns `subscription_id`,
/// `user_id`, `customer_id`, `status`, `fetched_at`.
pub const SELECT_HELD_SUBSCRIPTIONS: &str = "SELECT subscription_id, user_id, customer_id, \
status, fetched_at FROM subscriptions WHERE held = 1 ORDER BY fetched_at, subscription_id";

/// The batch of a held refresh: [`HOLD_SUBSCRIPTION`], then the reads of
/// every [`SubscriptionBatch`].
pub(crate) fn hold_subscription(binding: &CustomerBinding) -> SubscriptionBatch {
    SubscriptionBatch::new(
        Statement::new(
            HOLD_SUBSCRIPTION,
            vec![
                binding.subscription_id().into(),
                binding.revision().into(),
            ],
        ),
        binding.subscription_id(),
        binding.user_id(),
    )
}
