//! R-M3: `past_due` keeps access only inside the grace window that starts
//! when the first failed payment is stored (P-M2), also when Stripe's "leave the
//! subscription past-due" setting moves the period forward every month.

use super::*;
use crate::{SubscriptionApp, handle_subscription_event};
use stripe_protocol::Answer;
use subscription_payments::sql::{insert_customer, select_user_subscriptions};
use subscription_payments::{Access, PastDuePolicy, Status, StoredSubscription, access};

const DAHLIA: &str = "2026-08-26.dahlia";
const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const APP: SubscriptionApp<'static> = SubscriptionApp {
    secrets: &[SECRET],
    ownership: OWNER,
    known_prices: &["price_pro"],
};

/// The subscription in `status` during billing period `period` (0, 1, ...).
fn subscription(status: &str, period: i64) -> Value {
    let start = NOW + period * MONTH;
    json!({"object": "subscription", "id": "sub_1", "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false, "created": NOW - MONTH, "status": status,
        "cancel_at_period_end": false,
        "items": {"data": [{"quantity": 1, "price": {"id": "price_pro"},
            "current_period_start": start, "current_period_end": start + MONTH}]}})
}

async fn deliver(pool: &SqlitePool, id: &str, fresh: Value) {
    let raw = event(id, "customer.subscription.updated", DAHLIA, fresh.clone());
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

#[tokio::test]
async fn r_m3_past_due_access_ends_with_the_grace_window() {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    deliver(&pool, "evt_paid", subscription("active", 0)).await;
    // The renewal of period 1 fails; Stripe keeps the subscription
    // past-due and opens period 2 and 3 without any payment.
    deliver(&pool, "evt_failed", subscription("past_due", 1)).await;
    // The window starts at the database clock of that write (P-M2).
    let failed_at = stored(&pool).await[0].past_due_since.unwrap();
    assert_eq!(
        access(
            &stored(&pool).await,
            failed_at + DAY,
            0,
            PastDuePolicy::default()
        ),
        Access::Granted
    );
    deliver(&pool, "evt_period_2", subscription("past_due", 2)).await;
    deliver(&pool, "evt_period_3", subscription("past_due", 3)).await;
    let rows = stored(&pool).await;
    assert_eq!(
        access(&rows, failed_at + 8 * DAY, 0, PastDuePolicy::default()),
        Access::Denied
    );
    assert_eq!(
        access(&rows, NOW + 3 * MONTH + DAY, 0, PastDuePolicy::default()),
        Access::Denied
    );
    // The customer pays: access is back at once.
    deliver(&pool, "evt_recovered", subscription("active", 3)).await;
    let rows = stored(&pool).await;
    assert_eq!(
        access(&rows, NOW + 3 * MONTH + DAY, 0, PastDuePolicy::default()),
        Access::Granted
    );
}

#[tokio::test]
async fn r_m3_a_failed_payment_after_the_trial_starts_the_window_when_it_is_stored() {
    let pool = memory_db().await;
    run(&pool, &insert_customer("cus_user", "user_42", false, NOW))
        .await
        .unwrap();
    deliver(&pool, "evt_trial", subscription("trialing", 0)).await;
    deliver(&pool, "evt_failed", subscription("past_due", 1)).await;
    let rows = stored(&pool).await;
    // The database clock of the write that stored `past_due` (P-M2), not
    // the period start.
    let failed_at = rows[0].past_due_since.unwrap();
    assert_ne!(failed_at, NOW + MONTH);
    let deny = PastDuePolicy::Deny;
    assert_eq!(access(&rows, failed_at + 1, 0, deny), Access::Denied);
    let week = PastDuePolicy::default();
    assert_eq!(access(&rows, failed_at + DAY, 0, week), Access::Granted);
    assert_eq!(access(&rows, failed_at + 7 * DAY, 0, week), Access::Denied);
}
