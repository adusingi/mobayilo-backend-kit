//! The storage contract for Cloudflare D1 and SQLite.
//!
//! One row per subscription (not one "current" pointer per user), so a
//! second paid subscription keeps its own row and its own access when the
//! first ends (finding L6). Each row is written only from a fresh lookup,
//! by one guarded upsert: a terminal status is final, an older fetch never
//! overwrites a newer one, and a row never changes its user or customer.
//! Parameters are numbered (`?1`, `?2`, ...).

use crate::SubscriptionFact;
pub use stripe_protocol::sql::{Statement, Value};

/// The tables, for a D1 migration or a SQLite start-up.
///
/// - `subscription_customers`: the host's customer per user, written right
///   after the customer is created (before Checkout).
/// - `subscriptions`: the last fetched state of each subscription;
///   `trial_used` stays 1 once a trial was seen (trial per user, L5).
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS subscription_customers (
    customer_id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    livemode INTEGER NOT NULL CHECK(livemode IN (0, 1)),
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS subscription_customers_user ON subscription_customers(user_id);
CREATE TABLE IF NOT EXISTS subscriptions (
    subscription_id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    price_id TEXT NOT NULL,
    status TEXT NOT NULL,
    livemode INTEGER NOT NULL CHECK(livemode IN (0, 1)),
    created INTEGER NOT NULL,
    current_period_end INTEGER NOT NULL,
    cancel_at_period_end INTEGER NOT NULL CHECK(cancel_at_period_end IN (0, 1)),
    trial_used INTEGER NOT NULL CHECK(trial_used IN (0, 1)),
    fetched_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS subscriptions_user ON subscriptions(user_id);
"#;

/// Stores the customer of a user. `?1` customer id, `?2` user id, `?3`
/// livemode (0 or 1), `?4` now.
pub const INSERT_CUSTOMER: &str = "INSERT INTO subscription_customers \
(customer_id, user_id, livemode, created_at) VALUES (?1, ?2, ?3, ?4) \
ON CONFLICT(customer_id) DO NOTHING";

/// Loads the customer row for [`crate::CustomerBinding`]. `?1` customer id.
/// Returns `customer_id`, `user_id`, `livemode`.
pub const SELECT_CUSTOMER: &str = "SELECT customer_id, user_id, livemode \
FROM subscription_customers WHERE customer_id = ?1";

/// Writes the fresh state of one subscription. The update applies only if
/// the stored status is not terminal, the stored fetch is not newer (a
/// terminal status always applies, even against a skewed clock), and the
/// user and customer are the same. `?1` subscription id, `?2` user id,
/// `?3` customer id, `?4` price id, `?5` status, `?6` livemode, `?7`
/// created, `?8` current period end, `?9` cancel at period end, `?10`
/// trial used, `?11` fetched at. Returns the stored `status`; no row means
/// the stored row was kept.
pub const UPSERT_SUBSCRIPTION: &str = "INSERT INTO subscriptions \
(subscription_id, user_id, customer_id, price_id, status, livemode, created, \
current_period_end, cancel_at_period_end, trial_used, fetched_at) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
ON CONFLICT(subscription_id) DO UPDATE SET price_id = excluded.price_id, \
status = excluded.status, current_period_end = excluded.current_period_end, \
cancel_at_period_end = excluded.cancel_at_period_end, \
trial_used = CASE WHEN subscriptions.trial_used = 1 THEN 1 ELSE excluded.trial_used END, \
fetched_at = excluded.fetched_at \
WHERE subscriptions.status NOT IN ('canceled', 'incomplete_expired') \
AND (excluded.status IN ('canceled', 'incomplete_expired') \
OR subscriptions.fetched_at <= excluded.fetched_at) \
AND subscriptions.user_id = excluded.user_id \
AND subscriptions.customer_id = excluded.customer_id \
RETURNING status";

/// The subscriptions of a user that are not terminal. `?1` user id.
/// Returns `subscription_id`. More than one row is a duplicate (L6).
pub const SELECT_LIVE_SUBSCRIPTIONS: &str = "SELECT subscription_id FROM subscriptions \
WHERE user_id = ?1 AND status NOT IN ('canceled', 'incomplete_expired') \
ORDER BY created, subscription_id";

/// Every stored subscription of a user, for [`crate::access`] and
/// [`crate::plan_checkout`]. `?1` user id. Returns `subscription_id`,
/// `price_id`, `status`, `current_period_end`, `trial_used`.
pub const SELECT_USER_SUBSCRIPTIONS: &str = "SELECT subscription_id, price_id, status, \
current_period_end, trial_used FROM subscriptions WHERE user_id = ?1 \
ORDER BY created, subscription_id";

/// The statements of one applied event, for ONE D1 `batch`:
/// [`UPSERT_SUBSCRIPTION`] then [`SELECT_LIVE_SUBSCRIPTIONS`]. The last
/// statement returns the user's subscriptions that are not terminal; more
/// than one means the user pays twice: alert or refund (L6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionBatch {
    statements: Vec<Statement>,
}

impl SubscriptionBatch {
    /// The statements, in order.
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }
}

pub(crate) fn apply_subscription(fact: &SubscriptionFact, now: i64) -> SubscriptionBatch {
    SubscriptionBatch {
        statements: vec![
            Statement::new(
                UPSERT_SUBSCRIPTION,
                vec![
                    fact.subscription_id().into(),
                    fact.user_id().into(),
                    fact.customer_id().into(),
                    fact.price_id().into(),
                    fact.status().as_str().into(),
                    Value::flag(fact.livemode()),
                    fact.created().into(),
                    fact.current_period_end().into(),
                    Value::flag(fact.cancel_at_period_end()),
                    Value::flag(fact.used_trial()),
                    now.into(),
                ],
            ),
            Statement::new(SELECT_LIVE_SUBSCRIPTIONS, vec![fact.user_id().into()]),
        ],
    }
}

/// [`INSERT_CUSTOMER`] with its parameters.
pub fn insert_customer(customer_id: &str, user_id: &str, livemode: bool, now: i64) -> Statement {
    Statement::new(
        INSERT_CUSTOMER,
        vec![
            customer_id.into(),
            user_id.into(),
            Value::flag(livemode),
            now.into(),
        ],
    )
}

/// [`SELECT_CUSTOMER`] with its parameter.
pub fn select_customer(customer_id: &str) -> Statement {
    Statement::new(SELECT_CUSTOMER, vec![customer_id.into()])
}

/// [`SELECT_USER_SUBSCRIPTIONS`] with its parameter.
pub fn select_user_subscriptions(user_id: &str) -> Statement {
    Statement::new(SELECT_USER_SUBSCRIPTIONS, vec![user_id.into()])
}
