//! The one write of a fetched subscription state, and its ordering rule.
//!
//! Stripe's subscription object has no version number, and host clocks
//! disagree between machines, so the order of two fetches is decided by
//! two kinds of facts only:
//!
//! - **The row's `revision`, read before the fetch.** Every write adds 1.
//!   If the revision is unchanged when the batch runs, no write committed
//!   between the read and the batch. Every committed state was fetched
//!   before its own commit, so before the read, so before this fetch: this
//!   fetch is the newest, and it is stored as settled.
//! - **Facts of Stripe's state graph.** A terminal status is final; nothing
//!   returns to `incomplete`; `current_period_start` only moves forward.
//!
//! When neither decides (another write committed in between, same period,
//! different state), the stored row is kept and marked `unsettled`.
//! [`crate::access`] then answers `RefreshFirst`, never `Denied`, and a
//! refresh (a new read, fetch and batch) settles it.

/// The SQL conditions of [`UPSERT_SUBSCRIPTION`], in terms of the stored
/// row (`subscriptions.`) and the fetched state (`excluded.`); `?13` is the
/// revision read before the fetch.
macro_rules! back_to_incomplete {
    () => {
        "(excluded.status = 'incomplete' AND subscriptions.status <> 'incomplete')"
    };
}

macro_rules! proven_newest {
    () => {
        concat!(
            "(excluded.status IN ('canceled', 'incomplete_expired') \
OR (subscriptions.revision = ?13 AND NOT ",
            back_to_incomplete!(),
            "))"
        )
    };
}

macro_rules! applies {
    () => {
        concat!(
            "(",
            proven_newest!(),
            " OR (NOT ",
            back_to_incomplete!(),
            " AND ((subscriptions.status = 'incomplete' AND excluded.status <> 'incomplete') \
OR excluded.current_period_start > subscriptions.current_period_start)))"
        )
    };
}

macro_rules! undecided {
    () => {
        concat!(
            "(NOT ",
            applies!(),
            " AND NOT ",
            back_to_incomplete!(),
            " AND excluded.current_period_start = subscriptions.current_period_start \
AND NOT (excluded.status = subscriptions.status AND excluded.price_id = subscriptions.price_id \
AND excluded.current_period_end = subscriptions.current_period_end \
AND excluded.cancel_at_period_end = subscriptions.cancel_at_period_end))"
        )
    };
}

macro_rules! fetched {
    ($column:literal) => {
        concat!(
            $column,
            " = CASE WHEN ",
            applies!(),
            " THEN excluded.",
            $column,
            " ELSE subscriptions.",
            $column,
            " END, "
        )
    };
}

/// Writes one fetched state of a subscription (see the module rule above).
///
/// Nothing changes when the stored status is terminal, or when the user or
/// the customer differ. Otherwise the fetched state is stored when it is
/// proven newest (terminal, or the revision is unchanged since `?13` was
/// read: then `unsettled = 0`), or newer by Stripe's facts (a later
/// `current_period_start`, or leaving `incomplete`). An older period or a
/// return to `incomplete` changes nothing. A different state that neither
/// rule orders sets `unsettled = 1` and keeps the stored state. Every
/// write clears `held` ([`super::HOLD_SUBSCRIPTION`]): something changed,
/// so a refresh may settle the row again. Every write sets `written_at` to
/// the database clock (F2: [`crate::PAST_DUE_RECHECK_SECONDS`]).
///
/// `past_due_since` is the start of the grace window of
/// [`crate::PastDuePolicy`] (finding P-M2): the DATABASE clock at the
/// write that first stores `past_due`. Stripe gives no "failed since"
/// fact, and this is the one use of a clock in the contract; it orders
/// nothing. The start can be later than the real failure by the delivery
/// delay, never earlier. It stays fixed while the subscription does not
/// pay (`past_due`, `unpaid`, `paused`, `incomplete`, new periods without
/// a payment, a plan change), and only a stored paying state (`active` or
/// `trialing`) clears it, so no write restarts the window without a
/// payment. A state that is not stored (older, or undecided) changes
/// nothing.
///
/// `?1` subscription id, `?2` user id, `?3` customer id, `?4` price id
/// (empty for a terminal subscription without items: the stored one stays),
/// `?5` status, `?6` livemode, `?7` created, `?8` current period start,
/// `?9` current period end, `?10` cancel at period end, `?11` trial used,
/// `?12` fetched at (host time, audit only), `?13` the `revision` read
/// before the fetch (0 when there was no row). Returns `status` and
/// `unsettled` of the stored row; no row means nothing changed.
pub const UPSERT_SUBSCRIPTION: &str = concat!(
    "INSERT INTO subscriptions \
(subscription_id, user_id, customer_id, price_id, status, livemode, created, \
current_period_start, current_period_end, cancel_at_period_end, trial_used, fetched_at, \
revision, unsettled, past_due_since, written_at) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 1, 0, \
CASE WHEN ?5 = 'past_due' THEN CAST(strftime('%s', 'now') AS INTEGER) END, \
CAST(strftime('%s', 'now') AS INTEGER)) \
ON CONFLICT(subscription_id) DO UPDATE SET ",
    "price_id = CASE WHEN ",
    applies!(),
    " THEN coalesce(nullif(excluded.price_id, ''), subscriptions.price_id) \
ELSE subscriptions.price_id END, ",
    fetched!("status"),
    fetched!("current_period_start"),
    fetched!("current_period_end"),
    fetched!("cancel_at_period_end"),
    fetched!("fetched_at"),
    "past_due_since = CASE WHEN ",
    applies!(),
    " THEN CASE WHEN excluded.status IN ('active', 'trialing') THEN NULL \
ELSE coalesce(subscriptions.past_due_since, excluded.past_due_since) END \
ELSE subscriptions.past_due_since END, \
trial_used = CASE WHEN subscriptions.trial_used = 1 THEN 1 ELSE excluded.trial_used END, \
unsettled = CASE WHEN ",
    proven_newest!(),
    " THEN 0 WHEN ",
    applies!(),
    " THEN subscriptions.unsettled ELSE 1 END, \
revision = subscriptions.revision + 1, held = 0, \
written_at = CAST(strftime('%s', 'now') AS INTEGER) \
WHERE subscriptions.status NOT IN ('canceled', 'incomplete_expired') \
AND subscriptions.user_id = excluded.user_id \
AND subscriptions.customer_id = excluded.customer_id AND (",
    applies!(),
    " OR ",
    undecided!(),
    ") RETURNING status, unsettled"
);
