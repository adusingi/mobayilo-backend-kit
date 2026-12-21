//! F2 (final payments review): a `past_due` row that the window no longer
//! grants asks for a refresh, at most once per
//! `PAST_DUE_RECHECK_SECONDS` after the row's last write (a database
//! time), so a lost recovery event is repaired.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event, refresh_subscription};
use stripe_protocol::Answer;
use subscription_payments::sql::insert_customer;
use subscription_payments::{Access, PastDuePolicy, StoredSubscription, access};

const DAHLIA: &str = "2026-08-26.dahlia";
const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const WEEK: PastDuePolicy = PastDuePolicy::Grace { days: 7 };
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

fn subscription(status: &str, start: i64) -> Value {
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": start - MONTH, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": start, "current_period_end": start + MONTH}]}})
}

async fn deliver(pool: &SqlitePool, id: &str, fresh: &Value) {
    let raw = event(id, "customer.subscription.updated", DAHLIA, fresh.clone());
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some((200, body));
    let result = handle_subscription_event(pool, APP, &raw, &sign(&raw), NOW, fetch).await;
    assert_eq!(result.answer, Answer::Accept);
}

async fn refresh(pool: &SqlitePool, fresh: &Value) {
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some((200, body));
    let result = refresh_subscription(pool, APP, "cus_user", "sub_1", NOW, fetch).await;
    assert_eq!(result.answer, Answer::Accept);
}

async fn stored(pool: &SqlitePool) -> Vec<StoredSubscription> {
    stored_subscriptions(pool).await
}

/// The clock of the database, as the host's wall clock would read it.
async fn db_now(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT CAST(strftime('%s', 'now') AS INTEGER)")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A customer whose renewal failed `days` ago (the row is aged by hand),
/// and whose recovery event was lost.
async fn failed_days_ago(days: i64) -> (SqlitePool, i64) {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    let start = db_now(&pool).await - 20 * DAY;
    deliver(&pool, "evt_paid", &subscription("active", start)).await;
    deliver(&pool, "evt_failed", &subscription("past_due", start)).await;
    sqlx::query("UPDATE subscriptions SET past_due_since = past_due_since - ?1")
        .bind(days * DAY)
        .execute(&pool)
        .await
        .unwrap();
    (pool, start)
}

#[tokio::test]
async fn f2_a_lost_recovery_asks_for_a_refresh_once_the_window_denies() {
    let (pool, start) = failed_days_ago(8).await;
    sqlx::query("UPDATE subscriptions SET written_at = written_at - ?1")
        .bind(8 * DAY)
        .execute(&pool)
        .await
        .unwrap();
    let now = db_now(&pool).await;
    for policy in [WEEK, PastDuePolicy::Deny] {
        let rows = stored(&pool).await;
        assert_eq!(access(&rows, now, 0, policy), Access::RefreshFirst);
    }
    // The refresh reads Stripe's state: the customer paid.
    refresh(&pool, &subscription("active", start)).await;
    assert_eq!(access(&stored(&pool).await, now, 0, WEEK), Access::Granted);
}

#[tokio::test]
async fn f2_the_recheck_is_bounded_by_the_last_write() {
    let (pool, start) = failed_days_ago(8).await;
    let now = db_now(&pool).await;
    // The last write is less than a day old: denied, no Stripe call.
    let rows = stored(&pool).await;
    assert_eq!(access(&rows, now, 0, WEEK), Access::Denied);
    let recheck = rows[0].written_at + subscription_payments::PAST_DUE_RECHECK_SECONDS;
    assert_eq!(access(&rows, recheck, 0, WEEK), Access::Denied);
    assert_eq!(access(&rows, recheck + 1, 0, WEEK), Access::RefreshFirst);
    // A refresh that finds Stripe still `past_due` is a write: the next
    // check is a day later again.
    refresh(&pool, &subscription("past_due", start)).await;
    let rows = stored(&pool).await;
    assert!(rows[0].written_at >= now);
    assert_eq!(access(&rows, now + DAY, 0, WEEK), Access::Denied);
    let later = rows[0].written_at + DAY + 1;
    assert_eq!(access(&rows, later, 0, WEEK), Access::RefreshFirst);
}
