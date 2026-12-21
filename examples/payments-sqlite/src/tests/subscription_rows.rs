//! Subscription rows as a host reads them: the binding before a fetch and
//! the stored subscriptions for `access`.

use super::*;
use subscription_payments::sql::{select_customer, select_user_subscriptions};
use subscription_payments::{CustomerBinding, Status, StoredSubscription};

/// The binding of `cus_user` for `subscription_id`, from the row that
/// `select_customer` returned when it read `revision` (before the fetch).
pub(super) fn binding_at(subscription_id: &str, revision: i64) -> CustomerBinding {
    let query = select_customer("cus_user", subscription_id).unwrap();
    query
        .binding(|name| {
            Some(match name {
                "customer_id" => "cus_user".into(),
                "subscription_id" => subscription_id.into(),
                "user_id" => "user_42".into(),
                "livemode" => 0.into(),
                "revision" => revision.into(),
                _ => return None,
            })
        })
        .unwrap()
}

/// The stored subscriptions of `user_42`, read as a host reads them for
/// `access`.
pub(super) async fn stored_subscriptions(pool: &SqlitePool) -> Vec<StoredSubscription> {
    let statement = select_user_subscriptions("user_42");
    run(pool, &statement)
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
            held: row.get::<i64, _>("held") == 1,
            past_due_since: row.get("past_due_since"),
            written_at: row.get("written_at"),
        })
        .collect()
}
