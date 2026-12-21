//! R-N4: the prune statements delete only rows that exactly-once credit
//! and access no longer need.

use super::*;
use subscription_payments::sql::{PRUNE_MIN_AGE_SECONDS, prune_subscriptions};

const LATER: i64 = NOW + PRUNE_MIN_AGE_SECONDS + 1;

async fn count(pool: &SqlitePool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

fn foreign_refund() -> Vec<Statement> {
    let mut charge = refund(500);
    charge["payment_intent"] = json!("pi_other_app");
    planned(&topup_event("evt_foreign", "charge.refunded", charge))
}

#[tokio::test]
async fn r_n4_prune_keeps_purchases_ledgers_and_own_charges() {
    let pool = memory_db().await;
    let completed = topup_event(
        "evt_completed",
        "checkout.session.completed",
        session("paid"),
    );
    run_batch(&pool, &planned(&completed)).await.unwrap();
    run_batch(
        &pool,
        &planned(&topup_event("evt_refund", "charge.refunded", refund(100))),
    )
    .await
    .unwrap();
    run_batch(&pool, &foreign_refund()).await.unwrap();
    assert_eq!(count(&pool, "SELECT count(*) FROM topup_charges").await, 2);
    assert!(
        sql::prune(LATER, PRUNE_MIN_AGE_SECONDS - 1).is_err(),
        "too young"
    );
    let batch = sql::prune(LATER, PRUNE_MIN_AGE_SECONDS).unwrap();
    run_batch(&pool, batch.statements()).await.unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM topup_charges").await,
        2,
        "every refund row stays, also one no purchase holds (P-M1)"
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM topup_receipts").await, 0);
    assert_eq!(check_ledger(&pool).await, UNITS - 20);
    // A Stripe retry after the prune credits nothing again.
    run_batch(&pool, &planned(&completed)).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS - 20);
}

#[tokio::test]
async fn r_n4_a_young_refund_before_its_completion_is_kept() {
    let pool = memory_db().await;
    run_batch(
        &pool,
        &planned(&topup_event("evt_refund", "charge.refunded", refund(500))),
    )
    .await
    .unwrap();
    let batch = sql::prune(NOW + 3 * 86_400, PRUNE_MIN_AGE_SECONDS).unwrap();
    run_batch(&pool, batch.statements()).await.unwrap();
    let completed = topup_event(
        "evt_completed",
        "checkout.session.completed",
        session("paid"),
    );
    run_batch(&pool, &planned(&completed)).await.unwrap();
    assert_eq!(
        check_ledger(&pool).await,
        0,
        "the refund still withholds the credit"
    );
}

#[tokio::test]
async fn r_n4_prune_deletes_old_ended_subscriptions_but_keeps_trials() {
    let pool = memory_db().await;
    for (id, status, trial) in [
        ("sub_ended", "canceled", 0),
        ("sub_trial", "canceled", 1),
        ("sub_live", "active", 0),
    ] {
        sqlx::query(
            "INSERT INTO subscriptions VALUES (?1, 'user_42', 'cus_user', 'price_pro', ?2, 0, \
?3, ?3, ?3, 0, ?4, ?3, 1, 0, NULL, 0, ?3)",
        )
        .bind(id)
        .bind(status)
        .bind(NOW)
        .bind(trial)
        .execute(&pool)
        .await
        .unwrap();
    }
    assert!(prune_subscriptions(LATER, 86_400).is_err());
    let prune = prune_subscriptions(LATER, PRUNE_MIN_AGE_SECONDS).unwrap();
    run(&pool, &prune).await.unwrap();
    let left: Vec<String> =
        sqlx::query_scalar("SELECT subscription_id FROM subscriptions ORDER BY 1")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(left, ["sub_live", "sub_trial"]);
}

/// P-M1: a refund that is stored before its purchase binds the
/// PaymentIntent is never pruned, whatever its age. The completion event
/// was never processed; the success page is reloaded weeks later, and its
/// lookup binds the payment: the refund still withholds the credit.
#[tokio::test]
async fn p_m1_an_unbound_refund_survives_prune_and_withholds_a_late_lookup() {
    let pool = memory_db().await;
    // The creation answer binds the session (no PaymentIntent yet).
    run_batch(&pool, &planned_lookup(&session("open")))
        .await
        .unwrap();
    // The completion delivery failed for good; the full refund is stored.
    run_batch(
        &pool,
        &planned(&topup_event("evt_refund", "charge.refunded", refund(500))),
    )
    .await
    .unwrap();
    run_batch(
        &pool,
        &planned(&topup_event(
            "evt_dispute",
            "charge.dispute.created",
            dispute("dp_1", "needs_response"),
        )),
    )
    .await
    .unwrap();
    for age in [31, 365, 3650] {
        let batch = sql::prune(NOW + age * 86_400, PRUNE_MIN_AGE_SECONDS).unwrap();
        run_batch(&pool, batch.statements()).await.unwrap();
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM topup_charges").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM topup_disputes").await, 1);
    // Weeks later the customer reloads the success page: the lookup binds.
    run_batch(&pool, &planned_lookup(&session("paid")))
        .await
        .unwrap();
    assert_eq!(
        check_ledger(&pool).await,
        0,
        "the refund withholds the credit"
    );
}
