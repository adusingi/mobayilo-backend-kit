//! A terminal subscription without items is applied (review note on
//! R-L3): the row ends, keeps its price, and a late stale `active` cannot
//! bring access back.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event};
use stripe_protocol::Answer;
use subscription_payments::sql::insert_customer;
use subscription_payments::{Access, PastDuePolicy, Status, access};

const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

fn subscription(status: &str, items: bool) -> Value {
    let item = json!({"quantity": 1, "price": {"id": "price_pro"},
        "current_period_start": NOW - 100, "current_period_end": NOW + 2_592_000});
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": NOW - 100, "status": status,
        "cancel_at_period_end": false, "ended_at": NOW - 10,
        "items": {"data": if items { json!([item]) } else { json!([]) }}})
}

async fn deliver(pool: &SqlitePool, fresh: Value) {
    let raw = event(
        "evt_1",
        "customer.subscription.deleted",
        "2026-08-26.dahlia",
        fresh.clone(),
    );
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some((200, body));
    let result = handle_subscription_event(pool, APP, &raw, &sign(&raw), NOW, fetch).await;
    assert_eq!(result.answer, Answer::Accept);
}

#[tokio::test]
async fn p_n_a_cancellation_without_items_ends_access_and_stays_final() {
    for first_seen in [false, true] {
        let pool = memory_db().await;
        run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
            .await
            .unwrap();
        if !first_seen {
            deliver(&pool, subscription("active", true)).await;
        }
        deliver(&pool, subscription("canceled", false)).await;
        deliver(&pool, subscription("active", true)).await;
        let rows = stored_subscriptions(&pool).await;
        assert_eq!(rows[0].status, Status::Canceled, "first seen: {first_seen}");
        if !first_seen {
            assert_eq!(rows[0].price_id, "price_pro", "the stored price stays");
        }
        let result = access(&rows, NOW, 0, PastDuePolicy::default());
        assert_eq!(result, Access::Denied);
    }
}
