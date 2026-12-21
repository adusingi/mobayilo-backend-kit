//! The host's stored subscription rows and the access rule.

use crate::{Status, SubscriptionFact};

/// One row of [`crate::sql::SELECT_USER_SUBSCRIPTIONS`], built by the host
/// from its own database. It is trusted local state, not a provider fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredSubscription {
    /// The subscription id (`sub_...`).
    pub subscription_id: String,
    /// The price id.
    pub price_id: String,
    /// The stored status.
    pub status: Status,
    /// End of the stored billing period, Unix seconds.
    pub current_period_end: i64,
    /// True when the subscription had a trial.
    pub trial_used: bool,
}

impl From<&SubscriptionFact> for StoredSubscription {
    fn from(fact: &SubscriptionFact) -> Self {
        Self {
            subscription_id: fact.subscription_id().into(),
            price_id: fact.price_id().into(),
            status: fact.status(),
            current_period_end: fact.current_period_end(),
            trial_used: fact.used_trial(),
        }
    }
}

/// The access of a user, from [`access`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// A subscription grants access and its period (plus grace) has not ended.
    Granted,
    /// A subscription has a status that grants access but its stored period
    /// ended more than `grace` ago: an event was probably lost. Fetch the
    /// subscription again ([`crate::subscription_lookup_request`]) and apply
    /// it before you deny access.
    RefreshFirst,
    /// No subscription grants access.
    Denied,
}

/// The access rule: any one stored subscription whose status grants access
/// ([`Status::grants_access`]) and whose `current_period_end + grace_seconds`
/// is after `now`. A second subscription keeps access when the first ends.
pub fn access(subscriptions: &[StoredSubscription], now: i64, grace_seconds: i64) -> Access {
    let mut result = Access::Denied;
    for subscription in subscriptions
        .iter()
        .filter(|subscription| subscription.status.grants_access())
    {
        if subscription
            .current_period_end
            .saturating_add(grace_seconds)
            > now
        {
            return Access::Granted;
        }
        result = Access::RefreshFirst;
    }
    result
}

/// The ids of every subscription that is not terminal, after the first:
/// the user pays more than once. Alert an operator or refund (finding L6).
pub fn duplicates(subscriptions: &[StoredSubscription]) -> Vec<&str> {
    subscriptions
        .iter()
        .filter(|subscription| !subscription.status.terminal())
        .skip(1)
        .map(|subscription| subscription.subscription_id.as_str())
        .collect()
}
