//! P-L1: the revision is read before the fetch because the types allow no
//! other order. A binding comes only from the row of its own
//! `select_customer` query, the lookup request only from a binding, and
//! the revision travels inside the fetched state to the upsert.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event};
use stripe_protocol::Answer;
use stripe_protocol::sql::Value as Column;
use subscription_payments::sql::{insert_customer, select_customer};
use subscription_payments::{
    Access, CustomerBinding, Error, LifecycleOutcome, PastDuePolicy, Status, SubscriptionEvent,
    VerifiedLifecycleEvent, access, decide_lifecycle, parse_subscription_from_own_stripe_call,
    subscription_lookup_request, verify_subscription_event,
};

const DAHLIA: &str = "2026-08-26.dahlia";
const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

fn subscription(id: &str, status: &str, period: i64) -> Value {
    let start = NOW + period * MONTH;
    json!({"object": "subscription", "id": id, "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": NOW - MONTH, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": start, "current_period_end": start + MONTH}]}})
}

async fn deliver(pool: &SqlitePool, fresh: Value) {
    let raw = event(
        "evt_sub",
        "customer.subscription.updated",
        DAHLIA,
        fresh.clone(),
    );
    let body = fresh.to_string().into_bytes();
    let fetch = async |_: &stripe_protocol::Request| Some((200, body));
    let result = handle_subscription_event(pool, APP, &raw, &sign(&raw), NOW, fetch).await;
    assert_eq!(result.answer, Answer::Accept);
}

fn verified(id: &str, object: Value) -> VerifiedLifecycleEvent {
    let raw = event(id, "customer.subscription.updated", DAHLIA, object);
    match verify_subscription_event(&raw, &sign(&raw), &[SECRET], NOW, OWNER).unwrap() {
        SubscriptionEvent::Lifecycle(event) => event,
        SubscriptionEvent::Ignored(reason) => panic!("{reason:?}"),
    }
}

/// The host's read of its customer row for `subscription_id`.
async fn read(pool: &SqlitePool, subscription_id: &str) -> Result<CustomerBinding, Error> {
    let query = select_customer("cus_user", subscription_id).unwrap();
    let rows = run(pool, query.statement()).await.unwrap();
    let row = &rows[0];
    query.binding(|name| {
        let number = row.try_get::<i64, _>(name).map(Column::Integer);
        number
            .or_else(|_| row.try_get::<String, _>(name).map(Column::Text))
            .ok()
    })
}

async fn with_customer() -> SqlitePool {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn p_l1_a_read_after_the_fetch_cannot_settle_a_stale_state() {
    let pool = with_customer().await;
    deliver(&pool, subscription("sub_1", "active", 0)).await;
    // A slow delivery: its read and its request, then the fetch answers
    // the `past_due` of period 1 while the payment is not yet made.
    let pending = subscription_lookup_request(read(&pool, "sub_1").await.unwrap());
    let stale = subscription("sub_1", "past_due", 1)
        .to_string()
        .into_bytes();
    // Meanwhile the failure and the recovery are delivered and stored.
    deliver(&pool, subscription("sub_1", "past_due", 1)).await;
    deliver(&pool, subscription("sub_1", "active", 1)).await;
    // The host now reads its row again (the order of the review's t4),
    // but nothing takes that later revision: the state carries its own.
    let late = read(&pool, "sub_1").await.unwrap();
    assert_eq!(late.subscription_id(), "sub_1");
    let fresh = parse_subscription_from_own_stripe_call(200, &stale, &pending, OWNER).unwrap();
    let event = verified("evt_slow", subscription("sub_1", "past_due", 1));
    let LifecycleOutcome::Apply(batch) =
        decide_lifecycle(&event, &fresh, &["price_pro"], NOW).unwrap()
    else {
        panic!("applied")
    };
    run_batch(&pool, batch.statements()).await.unwrap();
    let rows = stored_subscriptions(&pool).await;
    assert_eq!((rows[0].status, rows[0].unsettled), (Status::Active, true));
    let later = NOW + MONTH + 8 * DAY;
    assert_eq!(
        access(&rows, later, 0, PastDuePolicy::default()),
        Access::RefreshFirst,
        "a payer is never denied by a stale state"
    );
}

#[tokio::test]
async fn p_l1_a_binding_comes_only_from_the_row_of_its_own_query() {
    let pool = with_customer().await;
    deliver(&pool, subscription("sub_1", "active", 0)).await;
    deliver(&pool, subscription("sub_2", "active", 0)).await;
    // No row read: no binding (a host cannot "pass 0").
    let query = select_customer("cus_user", "sub_1").unwrap();
    assert_eq!(query.clone().binding(|_| None), Err(Error::InvalidInput));
    // A revision outside 0 to 2^53 - 1 is not a row's revision.
    for revision in [-1, stripe_protocol::sql::MAX_SAFE_INTEGER + 1] {
        let fake = |name: &str| match name {
            "revision" => Some(Column::Integer(revision)),
            "livemode" => Some(Column::Integer(0)),
            "customer_id" => Some("cus_user".into()),
            "subscription_id" => Some("sub_1".into()),
            "user_id" => Some("user_42".into()),
            _ => None,
        };
        assert_eq!(query.clone().binding(fake), Err(Error::InvalidInput));
    }
    // The row of another subscription's query is refused.
    let other = select_customer("cus_user", "sub_2").unwrap();
    let rows = run(&pool, other.statement()).await.unwrap();
    let row = &rows[0];
    let column = |name: &str| {
        let number = row.try_get::<i64, _>(name).map(Column::Integer);
        number
            .or_else(|_| row.try_get::<String, _>(name).map(Column::Text))
            .ok()
    };
    assert_eq!(query.binding(column), Err(Error::InvalidInput));
    // A state fetched for sub_2 cannot decide an event of sub_1.
    let pending = subscription_lookup_request(read(&pool, "sub_2").await.unwrap());
    let body = subscription("sub_2", "active", 0).to_string().into_bytes();
    let fresh = parse_subscription_from_own_stripe_call(200, &body, &pending, OWNER).unwrap();
    let event = verified("evt_1", subscription("sub_1", "active", 0));
    assert_eq!(
        decide_lifecycle(&event, &fresh, &["price_pro"], NOW),
        Err(Error::InvalidInput)
    );
}
