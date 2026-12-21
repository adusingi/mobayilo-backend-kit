//! P-M2: the `past_due` grace window starts when the database first
//! stores the `past_due` state (the database clock), stays fixed while
//! the subscription does not pay, and is cleared only by a stored paying
//! state (`active` or `trialing`).

use super::*;
use crate::{SubscriptionApp, handle_subscription_event};
use std::time::{SystemTime, UNIX_EPOCH};
use stripe_protocol::Answer;
use subscription_payments::sql::{insert_customer, select_user_subscriptions};
use subscription_payments::{Access, PastDuePolicy, Status, StoredSubscription, access};

const DAHLIA: &str = "2026-08-26.dahlia";
const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const WEEK: PastDuePolicy = PastDuePolicy::Grace { days: 7 };
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro", "price_team"],
};

/// The database clock is the wall clock: Unix seconds now.
fn wall() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(elapsed.as_secs()).unwrap()
}

/// The subscription in `status` with a period that starts at `start`.
fn subscription(status: &str, start: i64, price: &str, cancel: bool) -> Value {
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": start - MONTH, "status": status,
        "cancel_at_period_end": cancel,
        "items": {"data": [{"quantity": 1, "price": {"id": price},
            "current_period_start": start, "current_period_end": start + MONTH}]}})
}

async fn deliver(pool: &SqlitePool, fresh: Value) {
    let raw = event(
        "evt_sub",
        "customer.subscription.updated",
        DAHLIA,
        fresh.clone(),
    );
    let header = sign(&raw);
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some(body);
    let result = handle_subscription_event(pool, APP, &raw, &header, NOW, fetch).await;
    assert_eq!(result.answer, Answer::Accept);
}

async fn stored(pool: &SqlitePool) -> Vec<StoredSubscription> {
    run(pool, &select_user_subscriptions("user_42"))
        .await
        .unwrap()
        .iter()
        .map(|row| StoredSubscription {
            subscription_id: row.get("subscription_id"),
            customer_id: row.get("customer_id"),
            price_id: row.get("price_id"),
            status: Status::parse(row.get("status")).unwrap(),
            current_period_end: row.get("current_period_end"),
            trial_used: row.get::<i64, _>("trial_used") == 1,
            unsettled: row.get::<i64, _>("unsettled") == 1,
            past_due_since: row.get("past_due_since"),
        })
        .collect()
}

async fn since(pool: &SqlitePool) -> Option<i64> {
    stored(pool).await[0].past_due_since
}

async fn with_customer() -> SqlitePool {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn p_m2_a_failure_on_day_25_keeps_access_for_the_whole_window() {
    let pool = with_customer().await;
    let start = wall() - 25 * DAY;
    deliver(&pool, subscription("active", start, "price_pro", false)).await;
    // Day 25: a mid-period invoice (an upgrade, or `send_invoice`) fails.
    let before = wall();
    deliver(&pool, subscription("past_due", start, "price_pro", false)).await;
    let failed = since(&pool).await.unwrap();
    assert!((before..=wall()).contains(&failed), "the database clock");
    let rows = stored(&pool).await;
    assert_eq!(access(&rows, failed + 60, 0, WEEK), Access::Granted);
    assert_eq!(
        access(&rows, failed + 60, 0, PastDuePolicy::Deny),
        Access::Denied
    );
    // Day 30: Stripe opens the next period, still without a payment.
    deliver(
        &pool,
        subscription("past_due", start + MONTH, "price_pro", false),
    )
    .await;
    let rows = stored(&pool).await;
    assert_eq!(rows[0].past_due_since, Some(failed), "the window stays");
    assert_eq!(
        access(&rows, failed + 7 * DAY - 1, 0, WEEK),
        Access::Granted
    );
    assert_eq!(access(&rows, failed + 7 * DAY, 0, WEEK), Access::Denied);
    let most = PastDuePolicy::Grace { days: 31 };
    assert_eq!(access(&rows, failed + 30 * DAY, 0, most), Access::Granted);
}

#[tokio::test]
async fn p_m2_a_state_that_was_never_stored_does_not_move_the_window() {
    let pool = with_customer().await;
    let start = wall() - 25 * DAY;
    deliver(&pool, subscription("active", start, "price_pro", false)).await;
    // A delivery that read the revision before another write committed:
    // its `past_due` is undecided, kept out of the row, and starts nothing.
    let revision: i64 = sqlx::query_scalar("SELECT revision FROM subscriptions")
        .fetch_one(&pool)
        .await
        .unwrap();
    deliver(&pool, subscription("active", start, "price_pro", true)).await;
    let stale = super::subscriptions::decided(
        "customer.subscription.updated",
        &subscription("past_due", start, "price_pro", false),
        NOW,
        revision,
    );
    run_batch(&pool, &stale).await.unwrap();
    let rows = stored(&pool).await;
    assert_eq!((rows[0].status, rows[0].unsettled), (Status::Active, true));
    assert_eq!(rows[0].past_due_since, None, "nothing stored, no window");
    // The refresh stores it: the window starts now, not at the period.
    let before = wall();
    deliver(&pool, subscription("past_due", start, "price_pro", false)).await;
    let failed = since(&pool).await.unwrap();
    assert!((before..=wall()).contains(&failed));
}

#[tokio::test]
async fn p_m2_only_a_stored_paying_state_starts_a_new_window() {
    let pool = with_customer().await;
    let start = wall() - 25 * DAY;
    deliver(&pool, subscription("active", start, "price_pro", false)).await;
    deliver(&pool, subscription("past_due", start, "price_pro", false)).await;
    // The window opened 6 days ago (the row is aged by hand).
    sqlx::query("UPDATE subscriptions SET past_due_since = past_due_since - ?1")
        .bind(6 * DAY)
        .execute(&pool)
        .await
        .unwrap();
    let opened = since(&pool).await.unwrap();
    // Plan change, cancel and reactivation, a repeated update (pause and
    // resume of collection), a new period, `unpaid` and back: no payment,
    // so the window stays where it opened.
    for (status, price, cancel, period) in [
        ("past_due", "price_team", false, 0),
        ("past_due", "price_team", true, 0),
        ("past_due", "price_team", false, 0),
        ("past_due", "price_team", false, 0),
        ("past_due", "price_team", false, 1),
        ("unpaid", "price_team", false, 1),
        ("past_due", "price_team", false, 2),
    ] {
        deliver(
            &pool,
            subscription(status, start + period * MONTH, price, cancel),
        )
        .await;
        assert_eq!(
            since(&pool).await,
            Some(opened),
            "{status} {price} {cancel}"
        );
    }
    let rows = stored(&pool).await;
    assert_eq!(access(&rows, opened + 7 * DAY, 0, WEEK), Access::Denied);
    // The customer pays: the window is cleared; a later failure opens a
    // new one at the database clock.
    deliver(
        &pool,
        subscription("active", start + 2 * MONTH, "price_team", false),
    )
    .await;
    assert_eq!(since(&pool).await, None);
    let before = wall();
    deliver(
        &pool,
        subscription("past_due", start + 3 * MONTH, "price_team", false),
    )
    .await;
    let failed = since(&pool).await.unwrap();
    assert!((before..=wall()).contains(&failed));
}
