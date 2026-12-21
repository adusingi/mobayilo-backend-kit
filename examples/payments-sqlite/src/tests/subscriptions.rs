//! H2, M3 and L6 on SQLite, D1 style: a stale or repeated event cannot
//! restore access after a cancellation, events that are not ours answer
//! 2xx, and a second subscription keeps its own access.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event};
use stripe_protocol::Answer;
use subscription_payments::sql::{insert_customer, select_user_subscriptions};
use subscription_payments::{
    Access, CustomerBinding, LifecycleIgnore, LifecycleOutcome, PastDuePolicy, Status,
    StoredSubscription, SubscriptionEvent, access, decide_lifecycle,
    parse_subscription_from_own_stripe_call, subscription_lookup_request,
    verify_subscription_event,
};

const DAHLIA: &str = "2026-08-26.dahlia";
const PRICES: &[&str] = &["price_pro"];
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: PRICES,
};

fn subscription(id: &str, status: &str, created: i64) -> Value {
    json!({"object": "subscription", "id": id, "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": created, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": NOW - 1000, "current_period_end": NOW + 2_592_000}]}})
}

async fn with_customer() -> SqlitePool {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    pool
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

/// The batch of one event, decided with a state fetched at `fetched_at`
/// (host time, audit only) after the row's `revision` was read.
pub(super) fn decided(kind: &str, fresh: &Value, fetched_at: i64, revision: i64) -> Vec<Statement> {
    let raw = event("evt_sub", kind, DAHLIA, fresh.clone());
    let SubscriptionEvent::Lifecycle(event) =
        verify_subscription_event(&raw, &sign(&raw), &[SECRET], NOW, OWNER).unwrap()
    else {
        panic!("ours");
    };
    let request = subscription_lookup_request(event.subscription_id()).unwrap();
    let body = fresh.to_string().into_bytes();
    let fresh = parse_subscription_from_own_stripe_call(&body, &request, OWNER).unwrap();
    let binding = CustomerBinding {
        customer_id: "cus_user",
        user_id: "user_42",
        livemode: false,
        revision,
    };
    match decide_lifecycle(&event, Some(binding), &fresh, PRICES, fetched_at).unwrap() {
        LifecycleOutcome::Apply(batch) => batch.statements().to_vec(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn m3_a_stale_fetch_cannot_restore_access_after_cancel_in_any_order() {
    let canceled = decided(
        "customer.subscription.deleted",
        &subscription("sub_1", "canceled", NOW - 1000),
        NOW,
        0,
    );
    // The stale "active" was fetched before, at the same second, and (clock
    // skew) after the cancellation's fetch.
    for fetched_at in [NOW - 5, NOW, NOW + 5] {
        let stale = decided(
            "customer.subscription.updated",
            &subscription("sub_1", "active", NOW - 1000),
            fetched_at,
            0,
        );
        let deliveries = [
            vec![Unit::Read, Unit::Batch(canceled.clone())],
            vec![Unit::Read, Unit::Batch(stale.clone())],
            vec![Unit::Batch(canceled.clone())],
        ];
        for order in interleavings(&[2, 2, 1]) {
            let pool = with_customer().await;
            let mut next = [0; 3];
            for delivery in order {
                if let Unit::Batch(statements) = &deliveries[delivery][next[delivery]] {
                    run_batch(&pool, statements).await.unwrap();
                }
                next[delivery] += 1;
            }
            let rows = stored(&pool).await;
            assert_eq!(rows[0].status, Status::Canceled, "fetched at {fetched_at}");
            assert_eq!(
                access(&rows, NOW, 0, PastDuePolicy::default()),
                Access::Denied
            );
        }
    }
}

#[tokio::test]
async fn replacement_rules_preserve_current_and_allow_equal_nonterminal_restore() {
    // Moved from subscription-payments: there is no "current" pointer any
    // more; each subscription has its own row and its own access.
    let pool = with_customer().await;
    let old = subscription("sub_old", "canceled", NOW - 200);
    let new = subscription("sub_new", "active", NOW - 100);
    run_batch(
        &pool,
        &decided("customer.subscription.created", &new, NOW, 0),
    )
    .await
    .unwrap();
    run_batch(
        &pool,
        &decided("customer.subscription.deleted", &old, NOW, 0),
    )
    .await
    .unwrap();
    assert_eq!(
        access(&stored(&pool).await, NOW, 0, PastDuePolicy::default()),
        Access::Granted
    );
    // A late, stale "active" for the canceled one changes nothing.
    let stale = subscription("sub_old", "active", NOW - 200);
    run_batch(
        &pool,
        &decided("customer.subscription.updated", &stale, NOW + 1, 1),
    )
    .await
    .unwrap();
    let rows = stored(&pool).await;
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .any(|row| row.subscription_id == "sub_old" && row.status == Status::Canceled)
    );
    // A nonterminal state can move back and forth with newer fetches (each
    // read the revision that the write before it left).
    let past_due = subscription("sub_new", "past_due", NOW - 100);
    run_batch(
        &pool,
        &decided("customer.subscription.updated", &past_due, NOW + 2, 1),
    )
    .await
    .unwrap();
    run_batch(
        &pool,
        &decided("customer.subscription.updated", &new, NOW + 3, 2),
    )
    .await
    .unwrap();
    let rows = stored(&pool).await;
    assert!(
        rows.iter()
            .any(|row| row.subscription_id == "sub_new" && row.status == Status::Active)
    );
}

#[tokio::test]
async fn h2_l6_the_endpoint_answers_and_a_second_subscription_keeps_access() {
    let db = file_db(1).await;
    let pool = &db.pools[0];
    run(pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    let deliver = |raw: Vec<u8>, fresh: Option<Value>| async move {
        let header = sign(&raw);
        handle_subscription_event(pool, APP, &raw, &header, NOW, async |_request: &_| {
            fresh.map(|value| value.to_string().into_bytes())
        })
        .await
    };
    let first = subscription("sub_first", "active", NOW - 100);
    let second = subscription("sub_second", "active", NOW - 50);
    let kind = "customer.subscription.created";
    let raw = event("evt_1", kind, DAHLIA, first.clone());
    assert_eq!(
        deliver(raw.clone(), None).await.answer,
        Answer::Retry,
        "fetch failed"
    );
    assert_eq!(
        deliver(raw.clone(), Some(first.clone())).await.answer,
        Answer::Accept
    );
    assert_eq!(
        deliver(raw, Some(first.clone())).await.live,
        ["sub_first"],
        "a retry"
    );
    let both = deliver(event("evt_2", kind, DAHLIA, second.clone()), Some(second)).await;
    assert_eq!(
        both.live,
        ["sub_first", "sub_second"],
        "a duplicate to alert on"
    );
    let mut canceled = first.clone();
    canceled["status"] = json!("canceled");
    let raw = event(
        "evt_3",
        "customer.subscription.deleted",
        DAHLIA,
        canceled.clone(),
    );
    deliver(raw, Some(canceled)).await;
    assert_eq!(
        access(&stored(pool).await, NOW, 0, PastDuePolicy::default()),
        Access::Granted
    );

    let mut foreign = first.clone();
    foreign["metadata"]["application_owner"] = json!("another_app");
    let result = deliver(event("evt_f", kind, DAHLIA, foreign), None).await;
    assert_eq!((result.answer, result.outcome), (Answer::Accept, None));
    let mut stranger = subscription("sub_stranger", "active", NOW);
    stranger["customer"] = json!("cus_stranger");
    let result = deliver(
        event("evt_s", kind, DAHLIA, stranger.clone()),
        Some(stranger),
    )
    .await;
    assert_eq!(
        result.outcome,
        Some(LifecycleOutcome::Ignore(LifecycleIgnore::UnknownCustomer))
    );
    let raw = event("evt_x", kind, DAHLIA, first.clone());
    let forged = handle_subscription_event(pool, APP, &raw, "t=1,v1=00", NOW, async |_: &_| None);
    assert_eq!(forged.await.answer, Answer::Reject);
    assert_eq!(stored(pool).await.len(), 2, "nothing else was stored");
    pool.close().await;
    assert_eq!(
        deliver(raw, Some(first)).await.answer,
        Answer::Retry,
        "storage down"
    );
}

#[tokio::test]
async fn r_l3_a_cancellation_with_two_items_ends_access() {
    let db = file_db(1).await;
    let pool = &db.pools[0];
    run(pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    let active = subscription("sub_1", "active", NOW - 100);
    let mut canceled = active.clone();
    canceled["status"] = json!("canceled");
    canceled["items"]["data"][0]["quantity"] = json!(2);
    for (id, kind, fresh) in [
        ("evt_1", "customer.subscription.updated", active),
        ("evt_2", "customer.subscription.deleted", canceled),
    ] {
        let raw = event(id, kind, DAHLIA, fresh.clone());
        let header = sign(&raw);
        let body = fresh.to_string().into_bytes();
        let fetch = async |_: &_| Some(body);
        let result = handle_subscription_event(pool, APP, &raw, &header, NOW, fetch).await;
        assert_eq!(result.answer, Answer::Accept);
    }
    let rows = stored(pool).await;
    assert_eq!(rows[0].status, Status::Canceled);
    let later = NOW + 1_000_000;
    assert_eq!(
        access(&rows, later, 0, PastDuePolicy::default()),
        Access::Denied
    );
}
