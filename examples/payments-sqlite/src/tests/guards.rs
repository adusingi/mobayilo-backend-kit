//! F7 (final payments review): SQL guards that the pure decisions shadow
//! in normal use, tested at the SQL level so that a regression shows.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event};
use stripe_protocol::Answer;
use subscription_payments::sql::insert_customer;

const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

fn subscription(customer: &str, user: &str, status: &str) -> Value {
    json!({"object": "subscription", "id": "sub_1", "customer": customer,
        "metadata": {"user_id": user, "application_owner": "example_app"},
        "livemode": false, "created": NOW - 100, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": NOW - 100, "current_period_end": NOW + 2_592_000}]}})
}

async fn deliver(pool: &SqlitePool, id: &str, fresh: &Value) -> Answer {
    let raw = event(
        id,
        "customer.subscription.updated",
        "2026-08-26.dahlia",
        fresh.clone(),
    );
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some((200, body));
    handle_subscription_event(pool, APP, &raw, &sign(&raw), NOW, fetch)
        .await
        .answer
}

async fn row(pool: &SqlitePool) -> (String, String, String) {
    let row = sqlx::query("SELECT user_id, customer_id, status FROM subscriptions")
        .fetch_one(pool)
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2))
}

#[tokio::test]
async fn f7_the_upsert_never_moves_a_subscription_to_another_user_or_customer() {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    let first = subscription("cus_user", "user_42", "active");
    assert_eq!(deliver(&pool, "evt_1", &first).await, Answer::Accept);
    let stored = ("user_42".into(), "cus_user".into(), "active".into());
    assert_eq!(row(&pool).await, stored);
    // The host's customer row now names another user, and Stripe's fact
    // agrees with it: the pure decision applies, only the SQL guard stops
    // the move.
    sqlx::query("UPDATE subscription_customers SET user_id = 'user_other'")
        .execute(&pool)
        .await
        .unwrap();
    let moved = subscription("cus_user", "user_other", "canceled");
    deliver(&pool, "evt_2", &moved).await;
    assert_eq!(row(&pool).await, stored, "another user");
    // A second customer row of the same user, and a fact that names it.
    run(&pool, &insert_customer("cus_other", "user_42", false, NOW))
        .await
        .unwrap();
    let moved = subscription("cus_other", "user_42", "canceled");
    deliver(&pool, "evt_3", &moved).await;
    assert_eq!(row(&pool).await, stored, "another customer");
}

#[tokio::test]
async fn f7_a_paymentintent_held_by_another_purchase_binds_nothing() {
    let pool = memory_db().await;
    let completed = topup_event("evt_1", "checkout.session.completed", session("paid"));
    run_batch(&pool, &planned(&completed)).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
    let mut second = purchase();
    second.purchase_id = "purchase_2".into();
    second.idempotency_key = "example_app_topup_purchase_2".into();
    crate::insert_purchase(&pool, &second).await.unwrap();
    // A session of the second purchase that names the first one's
    // PaymentIntent: the batch succeeds, binds nothing and credits nothing.
    let mut object = session("paid");
    object["id"] = json!("cs_2");
    object["metadata"]["purchase_id"] = json!("purchase_2");
    let batch = planned(&topup_event("evt_2", "checkout.session.completed", object));
    run_batch(&pool, &batch).await.unwrap();
    let row = sqlx::query(
        "SELECT state, payment_id, granted_units, needs_review FROM topup_purchases \
         WHERE purchase_id = 'purchase_2'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let state: (String, Option<String>, i64, i64) =
        (row.get(0), row.get(1), row.get(2), row.get(3));
    assert_eq!(state, ("pending".into(), None, 0, 1), "flagged, not bound");
    assert_eq!(
        check_ledger(&pool).await,
        UNITS,
        "the first purchase keeps its credit"
    );
}
