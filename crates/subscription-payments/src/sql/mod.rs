//! The storage contract for Cloudflare D1 and SQLite.
//!
//! One row per subscription (not one "current" pointer per user), so a
//! second paid subscription keeps its own row and its own access when the
//! first ends (finding L6). Each row is written only from a fresh lookup,
//! by one guarded upsert ([`UPSERT_SUBSCRIPTION`]): a terminal status is
//! final, fetches are ordered by the row's `revision` and by Stripe's facts
//! (never by a host clock), and a row never changes its user or customer.
//! Parameters are numbered (`?1`, `?2`, ...).
//!
//! The contract is for Cloudflare D1 and SQLite. PostgreSQL is not
//! supported in this release.

pub use crate::binding::CustomerQuery;
use crate::fields::valid_time;
use crate::{CustomerBinding, Error, SubscriptionFact};
pub use stripe_protocol::sql::{Statement, Value};

mod hold;
mod upsert;
pub(crate) use hold::hold_subscription;
pub use hold::{HOLD_SUBSCRIPTION, SELECT_HELD_SUBSCRIPTIONS, SELECT_SETTLEMENT};
pub use upsert::UPSERT_SUBSCRIPTION;

/// The tables, for a D1 migration or a SQLite start-up.
///
/// - `subscription_customers`: the host's customer per user, written right
///   after the customer is created (before Checkout).
/// - `subscriptions`: the last fetched state of each subscription;
///   `trial_used` stays 1 once a trial was seen (trial per user, L5);
///   `revision` counts the writes and `unsettled` is 1 while the order of
///   two fetches is not decided (see [`UPSERT_SUBSCRIPTION`]); `held` is 1
///   when a refresh could not settle the row ([`HOLD_SUBSCRIPTION`]);
///   `past_due_since` starts the grace window of a `past_due` status (the
///   database clock of the first write that stored it, P-M2);
///   `written_at` is the database clock of the row's last write, which
///   bounds the recheck of a denied `past_due` row (F2).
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
    current_period_start INTEGER NOT NULL,
    current_period_end INTEGER NOT NULL,
    cancel_at_period_end INTEGER NOT NULL CHECK(cancel_at_period_end IN (0, 1)),
    trial_used INTEGER NOT NULL CHECK(trial_used IN (0, 1)),
    fetched_at INTEGER NOT NULL,
    revision INTEGER NOT NULL CHECK(revision >= 1),
    unsettled INTEGER NOT NULL CHECK(unsettled IN (0, 1)),
    past_due_since INTEGER,
    held INTEGER NOT NULL DEFAULT 0 CHECK(held IN (0, 1)),
    written_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS subscriptions_user ON subscriptions(user_id);
"#;

/// Stores the customer of a user. `?1` customer id, `?2` user id, `?3`
/// livemode (0 or 1), `?4` now.
pub const INSERT_CUSTOMER: &str = "INSERT INTO subscription_customers \
(customer_id, user_id, livemode, created_at) VALUES (?1, ?2, ?3, ?4) \
ON CONFLICT(customer_id) DO NOTHING";

/// Loads the customer row and the subscription's `revision` for
/// [`crate::CustomerBinding`], in ONE statement, BEFORE the fetch. `?1`
/// customer id, `?2` subscription id. Returns `customer_id`,
/// `subscription_id` (`?2`), `user_id`, `livemode`, and `revision` (0 when
/// the subscription has no row yet). Read the row with
/// [`CustomerQuery::binding`].
pub const SELECT_CUSTOMER: &str = "SELECT c.customer_id, ?2 AS subscription_id, c.user_id, \
c.livemode, \
coalesce((SELECT s.revision FROM subscriptions AS s WHERE s.subscription_id = ?2), 0) \
AS revision FROM subscription_customers AS c WHERE c.customer_id = ?1";

/// The subscriptions of a user that are not terminal. `?1` user id.
/// Returns `subscription_id`. More than one row is a duplicate (L6).
pub const SELECT_LIVE_SUBSCRIPTIONS: &str = "SELECT subscription_id FROM subscriptions \
WHERE user_id = ?1 AND status NOT IN ('canceled', 'incomplete_expired') \
ORDER BY created, subscription_id";

/// Every stored subscription of a user, for [`crate::access`] and
/// [`crate::plan_checkout`]. `?1` user id. Returns `subscription_id`,
/// `customer_id`, `price_id`, `status`, `current_period_end`, `trial_used`,
/// `unsettled`, `past_due_since` (read it only for `past_due`), `held`,
/// `written_at`.
pub const SELECT_USER_SUBSCRIPTIONS: &str = "SELECT subscription_id, customer_id, price_id, \
status, current_period_end, trial_used, unsettled, past_due_since, held, written_at \
FROM subscriptions \
WHERE user_id = ?1 \
ORDER BY created, subscription_id";

/// The statements of one applied event or refresh, for ONE D1 `batch`:
/// the write ([`UPSERT_SUBSCRIPTION`], or [`HOLD_SUBSCRIPTION`] for a
/// held refresh), then [`SELECT_SETTLEMENT`], then
/// [`SELECT_LIVE_SUBSCRIPTIONS`]. The second statement returns the row's
/// `unsettled` and `held` after the write, read in the same unit: when
/// `unsettled` is 1 and `held` is 0, refresh the subscription
/// ([`crate::decide_refresh`]) now or before the next access check. The
/// last statement returns the user's subscriptions that are not terminal;
/// more than one means the user pays twice: alert or refund (L6).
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

impl SubscriptionBatch {
    pub(crate) fn new(write: Statement, subscription_id: &str, user_id: &str) -> Self {
        Self {
            statements: vec![
                write,
                Statement::new(SELECT_SETTLEMENT, vec![subscription_id.into()]),
                Statement::new(SELECT_LIVE_SUBSCRIPTIONS, vec![user_id.into()]),
            ],
        }
    }
}

pub(crate) fn apply_subscription(
    fact: &SubscriptionFact,
    binding: &CustomerBinding,
    now: i64,
) -> SubscriptionBatch {
    SubscriptionBatch::new(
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
                fact.current_period_start().into(),
                fact.current_period_end().into(),
                Value::flag(fact.cancel_at_period_end()),
                Value::flag(fact.used_trial()),
                now.into(),
                binding.revision().into(),
            ],
        ),
        fact.subscription_id(),
        fact.user_id(),
    )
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

/// [`SELECT_CUSTOMER`] for one customer and one subscription. Run
/// [`CustomerQuery::statement`] BEFORE the fetch and read its row with
/// [`CustomerQuery::binding`]; the lookup request is made from that
/// binding ([`crate::subscription_lookup_request`]). `InvalidInput` for an
/// id that is not `cus_...` or `sub_...`.
pub fn select_customer(customer_id: &str, subscription_id: &str) -> Result<CustomerQuery, Error> {
    CustomerQuery::new(customer_id, subscription_id)
}

/// The shortest age of a pruned subscription row: 30 days, ten times
/// Stripe's retry window, so no delivery that fetched before the end can
/// still re-insert the row.
pub const PRUNE_MIN_AGE_SECONDS: i64 = 30 * 24 * 60 * 60;

/// Deletes terminal subscription rows fetched before `?1` that never had a
/// trial (a row with `trial_used = 1` is kept: one trial per user, L5).
pub const PRUNE_SUBSCRIPTIONS: &str = "DELETE FROM subscriptions WHERE fetched_at < ?1 \
AND status IN ('canceled', 'incomplete_expired') AND trial_used = 0";

/// [`PRUNE_SUBSCRIPTIONS`] for rows older than `older_than_seconds` (at
/// least [`PRUNE_MIN_AGE_SECONDS`]) at `now`.
pub fn prune_subscriptions(now: i64, older_than_seconds: i64) -> Result<Statement, Error> {
    if !valid_time(now) || older_than_seconds < PRUNE_MIN_AGE_SECONDS {
        return Err(Error::InvalidInput);
    }
    Ok(Statement::new(
        PRUNE_SUBSCRIPTIONS,
        vec![now.saturating_sub(older_than_seconds).into()],
    ))
}

/// [`SELECT_USER_SUBSCRIPTIONS`] with its parameter.
pub fn select_user_subscriptions(user_id: &str) -> Statement {
    Statement::new(SELECT_USER_SUBSCRIPTIONS, vec![user_id.into()])
}
