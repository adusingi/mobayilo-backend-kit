//! F1 (final payments review): a Stripe error answer to a refresh (429,
//! 5xx, 401: a non-2xx status with Stripe's error JSON) is a failure that
//! the host retries. It never holds the row, so `access` keeps asking for
//! the refresh instead of judging a stale state.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event, refresh_subscription};
use stripe_protocol::Answer;
use subscription_payments::sql::insert_customer;
use subscription_payments::{Access, PastDuePolicy, StoredSubscription, access};

const DAHLIA: &str = "2026-08-26.dahlia";
const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

/// Stripe's error answers: the status and the body Stripe sends with it.
const ERRORS: [(u16, &str); 3] = [
    (
        429,
        r#"{"error":{"type":"rate_limit_error","code":"rate_limit","message":"Too many requests"}}"#,
    ),
    (
        500,
        r#"{"error":{"type":"api_error","message":"An unknown error occurred"}}"#,
    ),
    (
        401,
        r#"{"error":{"type":"invalid_request_error","message":"Invalid API Key provided"}}"#,
    ),
];

fn subscription(status: &str, start: i64, cancel: bool) -> Value {
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": start - MONTH, "status": status,
        "cancel_at_period_end": cancel,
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

async fn stored(pool: &SqlitePool) -> Vec<StoredSubscription> {
    stored_subscriptions(pool).await
}

/// A customer with one stored `active` row that started at `start`.
async fn active_since(start: i64) -> SqlitePool {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    deliver(&pool, "evt_p0", &subscription("active", start, false)).await;
    pool
}

/// Refreshes with each error answer and checks that nothing changed: the
/// handler answers `Retry`, the row is the same, and `access` still asks
/// for a refresh at `at`.
async fn every_error_leaves_the_row(pool: &SqlitePool, at: i64) {
    for (status, body) in ERRORS {
        let before = stored(pool).await;
        let fetch = async |_: &stripe_protocol::Request| Some((status, body.as_bytes().to_vec()));
        let result = refresh_subscription(pool, APP, "cus_user", "sub_1", NOW, fetch).await;
        assert_eq!(result.answer, Answer::Retry, "{status}");
        assert_eq!(result.refresh, None, "{status}");
        assert_eq!(stored(pool).await, before, "{status}: the row is unchanged");
        let after = access(&stored(pool).await, at, 0, PastDuePolicy::default());
        assert_eq!(after, Access::RefreshFirst, "{status}");
    }
}

#[tokio::test]
async fn f1_a_stripe_error_answer_never_holds_a_row_whose_period_ended() {
    // The stored period ended 5 days ago: the renewal event was lost.
    let start = NOW - MONTH - 5 * DAY;
    let pool = active_since(start).await;
    assert_eq!(
        access(&stored(&pool).await, NOW, 0, PastDuePolicy::default()),
        Access::RefreshFirst
    );
    every_error_leaves_the_row(&pool, NOW).await;
    assert_eq!(
        access(
            &stored(&pool).await,
            NOW + 20 * DAY,
            0,
            PastDuePolicy::default()
        ),
        Access::RefreshFirst,
        "a later check still asks; it never denies a payer"
    );
}

#[tokio::test]
async fn f1_a_stripe_error_answer_never_holds_an_unsettled_row() {
    let start = NOW - 10 * DAY;
    let pool = active_since(start).await;
    sqlx::query("UPDATE subscriptions SET unsettled = 1")
        .execute(&pool)
        .await
        .unwrap();
    every_error_leaves_the_row(&pool, NOW).await;
    assert!(
        !stored(&pool).await[0].held,
        "never granted on a held stale state"
    );
}

#[tokio::test]
async fn f1_a_2xx_body_that_is_not_a_subscription_is_a_failure() {
    let pool = active_since(NOW - MONTH - 5 * DAY).await;
    for body in [
        r#"{"error":{"type":"api_error"}}"#,
        r#"{"object":"customer","id":"cus_user"}"#,
    ] {
        let fetch = async |_: &stripe_protocol::Request| Some((200, body.as_bytes().to_vec()));
        let result = refresh_subscription(&pool, APP, "cus_user", "sub_1", NOW, fetch).await;
        assert_eq!(result.answer, Answer::Retry, "{body}");
        assert!(!stored(&pool).await[0].held, "{body}");
    }
}
