//! The host's stored subscription rows and the access rule.

use crate::{Status, SubscriptionFact};

/// One row of [`crate::sql::SELECT_USER_SUBSCRIPTIONS`], built by the host
/// from its own database. It is trusted local state, not a provider fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredSubscription {
    /// The subscription id (`sub_...`).
    pub subscription_id: String,
    /// The customer id (`cus_...`), to load the binding of a refresh.
    pub customer_id: String,
    /// The price id.
    pub price_id: String,
    /// The stored status.
    pub status: Status,
    /// End of the stored billing period, Unix seconds.
    pub current_period_end: i64,
    /// True when the subscription had a trial.
    pub trial_used: bool,
    /// True while the order of two fetches is not decided: the stored
    /// state may be stale, so [`access`] answers `RefreshFirst`.
    pub unsettled: bool,
    /// True when a refresh could not store Stripe's state (P-L2): an
    /// operator must look. [`access`] reads the stored state and never
    /// asks for a refresh of a held row; the next write clears it.
    pub held: bool,
    /// The start of the grace window of a `past_due` status: the database
    /// clock when the row first stored `past_due` since its last paying
    /// state (P-M2). Read only for a `past_due` status; `None` for a
    /// `past_due` row means "not stored yet" and asks for a refresh.
    pub past_due_since: Option<i64>,
    /// The database clock of the row's last write (F2): a `past_due` row
    /// that the window does not grant asks for a refresh once
    /// [`PAST_DUE_RECHECK_SECONDS`] have passed since it. 0 when unknown.
    pub written_at: i64,
}

impl From<&SubscriptionFact> for StoredSubscription {
    fn from(fact: &SubscriptionFact) -> Self {
        Self {
            subscription_id: fact.subscription_id().into(),
            customer_id: fact.customer_id().into(),
            price_id: fact.price_id().into(),
            status: fact.status(),
            current_period_end: fact.current_period_end(),
            trial_used: fact.used_trial(),
            unsettled: false,
            held: false,
            // Only the database knows when it first stored `past_due`, and
            // when it last wrote the row.
            past_due_since: None,
            written_at: 0,
        }
    }
}

/// The access of a user, from [`access`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// A subscription grants access and its period (plus grace) has not ended.
    Granted,
    /// The stored state cannot decide: a subscription is `unsettled` (the
    /// order of two fetches was not decided), or its status grants access
    /// but its stored period ended more than `grace` ago (an event was
    /// probably lost), or a `past_due` row outside its window was last
    /// written more than [`PAST_DUE_RECHECK_SECONDS`] ago (a recovery may
    /// have been lost). Refresh it ([`crate::sql::select_customer`],
    /// [`crate::subscription_lookup_request`], [`crate::decide_refresh`])
    /// and ask again before you deny access. Never for a `held` row. A
    /// refresh that ends in a batch writes the row, so this asks for at
    /// most one refresh per write; a refresh that fails (`Err`) writes
    /// nothing, so throttle failed refreshes yourself (F7b).
    RefreshFirst,
    /// No subscription grants access.
    Denied,
}

/// Longest grace window of [`PastDuePolicy::Grace`]; a larger value
/// counts as this many days. Access without payment is never unlimited.
pub const MAX_PAST_DUE_GRACE_DAYS: u8 = 31;

/// How often a `past_due` row that the window does not grant asks for a
/// refresh (F2): when more than this many seconds passed since the row's
/// last write (`written_at`, the database clock). A recovery whose event
/// was lost is then found by at most one Stripe call a day per row; a
/// refresh that finds `past_due` again writes the row and so starts the
/// next day.
pub const PAST_DUE_RECHECK_SECONDS: i64 = 86_400;

/// Whether a `past_due` subscription (Stripe failed to collect a renewal
/// and still retries) keeps access. An owner decision; the default is
/// `Grace { days: 7 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PastDuePolicy {
    /// No access from the first failed payment.
    Deny,
    /// Access for `days` (at most [`MAX_PAST_DUE_GRACE_DAYS`]) from the
    /// moment the database first stored the failed payment
    /// (`past_due_since`), also when Stripe opens new periods without a
    /// payment ("leave the subscription past-due" in the Billing settings).
    /// The window can start later than the real failure by the delivery
    /// delay, never earlier.
    Grace {
        /// Length of the window in days.
        days: u8,
    },
}

impl Default for PastDuePolicy {
    fn default() -> Self {
        Self::Grace { days: 7 }
    }
}

impl PastDuePolicy {
    /// The end of the window for a failure at `since`, or `None` for `Deny`.
    fn window_end(self, since: i64) -> Option<i64> {
        match self {
            Self::Deny => None,
            Self::Grace { days } => {
                let days = i64::from(days.min(MAX_PAST_DUE_GRACE_DAYS));
                Some(since.saturating_add(days * 86_400))
            }
        }
    }
}

/// What one stored subscription says about access at `now`.
fn decide(
    subscription: &StoredSubscription,
    now: i64,
    grace: i64,
    policy: PastDuePolicy,
) -> Access {
    if subscription.status.terminal() {
        return Access::Denied;
    }
    if subscription.held {
        // No refresh can settle it: the stored state decides, and what
        // would need a refresh is denied (P-L2).
        let stored = StoredSubscription {
            held: false,
            unsettled: false,
            ..subscription.clone()
        };
        return match decide(&stored, now, grace, policy) {
            Access::RefreshFirst => Access::Denied,
            other => other,
        };
    }
    if subscription.unsettled {
        return Access::RefreshFirst;
    }
    let grants = match subscription.status {
        Status::Active | Status::Trialing => true,
        Status::PastDue => match subscription.past_due_since {
            None => return Access::RefreshFirst,
            Some(since) if policy.window_end(since).is_some_and(|end| end > now) => true,
            Some(_) if now.saturating_sub(subscription.written_at) > PAST_DUE_RECHECK_SECONDS => {
                // A recovery event may have been lost (F2).
                return Access::RefreshFirst;
            }
            Some(_) => false,
        },
        _ => false,
    };
    if !grants {
        Access::Denied
    } else if subscription.current_period_end.saturating_add(grace) > now {
        Access::Granted
    } else {
        Access::RefreshFirst
    }
}

/// The access rule: any one settled subscription whose status grants
/// access and whose `current_period_end + grace_seconds` is after `now`.
/// `active` and `trialing` grant; `past_due` grants inside the window of
/// `past_due` ([`PastDuePolicy`]); the others deny. A second subscription
/// keeps access when the first ends. An unsettled subscription that is not
/// terminal never grants and never denies: it asks for a refresh, as a
/// granting status whose period ended does (an event was probably lost).
/// A `past_due` row that the window does not grant asks for a refresh
/// once a day after its last write ([`PAST_DUE_RECHECK_SECONDS`]), so a
/// lost recovery is found. A `held` row is judged by its stored state
/// alone: where it would ask for a refresh, it is denied.
///
/// `now` is the wall clock in Unix seconds (on a Worker,
/// `Math.floor(Date.now() / 1000)`), never a fixed or replayed time: it is
/// compared with `past_due_since` and `written_at`, which the database
/// clock wrote. A difference between the two clocks moves the window and
/// the recheck by that difference (seconds on Workers with D1).
pub fn access(
    subscriptions: &[StoredSubscription],
    now: i64,
    grace_seconds: i64,
    past_due: PastDuePolicy,
) -> Access {
    let mut result = Access::Denied;
    for subscription in subscriptions {
        match decide(subscription, now, grace_seconds, past_due) {
            Access::Granted => return Access::Granted,
            Access::RefreshFirst => result = Access::RefreshFirst,
            Access::Denied => {}
        }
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
