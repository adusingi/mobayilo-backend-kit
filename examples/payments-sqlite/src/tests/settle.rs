//! P-L2: a refresh says truthfully whether the row is still unsettled, and
//! a refresh that cannot settle the row holds it, so `access` stops asking
//! for refreshes (a bounded number of Stripe calls) until the next write.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event, refresh_subscription};
use std::cell::Cell;
use stripe_protocol::Answer;
use subscription_payments::sql::insert_customer;
use subscription_payments::{
    Access, HoldReason, Mismatch, PastDuePolicy, RefreshOutcome, StoredSubscription, access,
};

const DAHLIA: &str = "2026-08-26.dahlia";
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

fn subscription(status: &str) -> Value {
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": NOW - 100, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": NOW - 100, "current_period_end": NOW + 2_592_000}]}})
}

async fn stored(pool: &SqlitePool) -> Vec<StoredSubscription> {
    stored_subscriptions(pool).await
}

async fn deliver(pool: &SqlitePool, fresh: Value) {
    let raw = event(
        "evt_a",
        "customer.subscription.updated",
        DAHLIA,
        fresh.clone(),
    );
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some((200, body));
    let result = handle_subscription_event(pool, APP, &raw, &sign(&raw), NOW, fetch).await;
    assert_eq!(result.answer, Answer::Accept);
}

/// A stored `active` row that an undecided write left unsettled.
async fn unsettled_row() -> SqlitePool {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    deliver(&pool, subscription("active")).await;
    sqlx::query("UPDATE subscriptions SET unsettled = 1")
        .execute(&pool)
        .await
        .unwrap();
    pool
}

/// What a host does on each request: refresh while `access` asks for it,
/// at most `limit` times. Returns the answer and the Stripe calls made.
async fn check_access(pool: &SqlitePool, answer: &Value, at: i64, limit: usize) -> (Access, usize) {
    let calls = Cell::new(0);
    for _ in 0..limit {
        let result = access(&stored(pool).await, at, 0, PastDuePolicy::default());
        if result != Access::RefreshFirst {
            return (result, calls.get());
        }
        let body = answer.to_string().into_bytes();
        let fetch = async |_: &stripe_protocol::Request| {
            calls.set(calls.get() + 1);
            Some((200, body))
        };
        let refreshed = refresh_subscription(pool, APP, "cus_user", "sub_1", NOW, fetch).await;
        let row = &stored(pool).await[0];
        assert_eq!(refreshed.answer, Answer::Accept);
        assert_eq!(
            refreshed.unsettled, row.unsettled,
            "the refresh tells the truth"
        );
        assert_eq!(refreshed.held, row.held);
    }
    (
        access(&stored(pool).await, at, 0, PastDuePolicy::default()),
        calls.get(),
    )
}

#[tokio::test]
async fn p_l2_a_refresh_that_cannot_settle_holds_the_row_after_one_call() {
    let mut unknown_price = subscription("active");
    unknown_price["items"]["data"][0]["price"]["id"] = json!("price_new");
    let mut two_seats = subscription("active");
    two_seats["items"]["data"][0]["quantity"] = json!(2);
    let mut other_user = subscription("active");
    other_user["metadata"]["user_id"] = json!("user_other");
    let mut unknown_status = subscription("active");
    unknown_status["status"] = json!("suspended");
    let reasons = [
        HoldReason::UnknownPrice,
        HoldReason::Unreadable,
        HoldReason::Mismatch(Mismatch::User),
        HoldReason::Unreadable,
    ];
    let answers = [unknown_price, two_seats, other_user, unknown_status];
    for (answer, reason) in answers.iter().zip(reasons) {
        let pool = unsettled_row().await;
        let (result, calls) = check_access(&pool, answer, NOW, 5).await;
        assert_eq!((result, calls), (Access::Granted, 1), "{answer}");
        let rows = stored(&pool).await;
        assert!(rows[0].held && rows[0].unsettled, "held, still unsettled");
        let body = answer.to_string().into_bytes();
        let fetch = async |_: &stripe_protocol::Request| Some((200, body));
        let again = refresh_subscription(&pool, APP, "cus_user", "sub_1", NOW, fetch).await;
        assert!(matches!(again.refresh, Some(RefreshOutcome::Hold(r, _)) if r == reason));
        // The next stored write clears the hold and settles the row.
        deliver(&pool, subscription("active")).await;
        let rows = stored(&pool).await;
        assert!(!rows[0].held && !rows[0].unsettled);
    }
}

#[tokio::test]
async fn p_l2_a_held_row_whose_period_ended_is_denied_without_more_calls() {
    let pool = unsettled_row().await;
    sqlx::query("UPDATE subscriptions SET unsettled = 0")
        .execute(&pool)
        .await
        .unwrap();
    // The renewal was never delivered; Stripe now answers a price the host
    // does not sell. One refresh, then the stored (ended) period decides.
    let mut moved = subscription("active");
    moved["items"]["data"][0]["price"]["id"] = json!("price_new");
    let after = NOW + 2_592_000 + 1;
    let (result, calls) = check_access(&pool, &moved, after, 5).await;
    assert_eq!((result, calls), (Access::Denied, 1));
}

#[tokio::test]
async fn p_l2_an_interleaved_refresh_reports_the_row_unsettled() {
    let pool = unsettled_row().await;
    let body = subscription("active").to_string().into_bytes();
    // Another write commits between the read and the batch; the fetched
    // state equals the stored one, so the refresh writes nothing.
    let fetch = async |_: &stripe_protocol::Request| {
        sqlx::query("UPDATE subscriptions SET revision = revision + 1")
            .execute(&pool)
            .await
            .unwrap();
        Some((200, body))
    };
    let refreshed = refresh_subscription(&pool, APP, "cus_user", "sub_1", NOW, fetch).await;
    assert_eq!(refreshed.answer, Answer::Accept);
    assert!(stored(&pool).await[0].unsettled);
    assert!(refreshed.unsettled, "the row is still unsettled");
}

#[tokio::test]
async fn f7_a_hold_after_an_interleaved_write_holds_nothing() {
    let pool = unsettled_row().await;
    let mut moved = subscription("active");
    moved["items"]["data"][0]["price"]["id"] = json!("price_new");
    let body = moved.to_string().into_bytes();
    // A write commits between the refresh's read and its `Hold` batch (it
    // keeps the state and the row unsettled); the hold of the old revision
    // must not hide that write.
    let fetch = async |_: &stripe_protocol::Request| {
        sqlx::query("UPDATE subscriptions SET revision = revision + 1")
            .execute(&pool)
            .await
            .unwrap();
        Some((200, body))
    };
    let refreshed = refresh_subscription(&pool, APP, "cus_user", "sub_1", NOW, fetch).await;
    assert!(matches!(
        refreshed.refresh,
        Some(RefreshOutcome::Hold(HoldReason::UnknownPrice, _))
    ));
    let row = &stored(&pool).await[0];
    assert_eq!((row.held, row.unsettled), (false, true));
    assert_eq!((refreshed.held, refreshed.unsettled), (false, true));
    let now = access(&stored(&pool).await, NOW, 0, PastDuePolicy::default());
    assert_eq!(now, Access::RefreshFirst, "the newer write asks again");
}
