//! F5 and F6 (final payments review): a readable Stripe dispute event wins
//! over an operator's close, and `SELECT_REVIEW` lists open and lost
//! disputes.

use super::*;
use stripe_protocol::DisputeStatus;
use topup_payments::sql::{ChargeReview, DisputeReview, release_charge_hold, resolve_dispute};

async fn deliver(pool: &SqlitePool, id: &str, kind: &str, object: Value) {
    run_batch(pool, &planned(&topup_event(id, kind, object)))
        .await
        .unwrap();
}

/// A paid purchase whose dispute `dp_1` arrived unreadable (stored open,
/// the charge held), then the operator closed it with `status` and
/// released the hold.
async fn closed_by_the_operator(status: DisputeStatus) -> SqlitePool {
    let pool = memory_db().await;
    deliver(
        &pool,
        "evt_c",
        "checkout.session.completed",
        session("paid"),
    )
    .await;
    let mut unreadable = dispute("dp_1", "needs_response");
    unreadable.as_object_mut().unwrap().remove("livemode");
    deliver(&pool, "evt_d", "charge.dispute.created", unreadable).await;
    assert_eq!(check_ledger(&pool).await, 0);
    let review = DisputeReview {
        payment_id: "pi_1",
        dispute_id: "dp_1",
        status,
        decision_id: "ticket_1",
    };
    let batch = resolve_dispute(review, NOW).unwrap();
    run_batch(&pool, batch.statements()).await.unwrap();
    let release = ChargeReview {
        payment_id: "pi_1",
        currency: "usd",
        charged_minor: 500,
        refunded_minor: 0,
        decision_id: "ticket_2",
    };
    let batch = release_charge_hold(release, NOW).unwrap();
    run_batch(&pool, batch.statements()).await.unwrap();
    pool
}

#[tokio::test]
async fn f5_a_readable_stripe_result_wins_over_an_operator_close() {
    let pool = closed_by_the_operator(DisputeStatus::Won).await;
    assert_eq!(check_ledger(&pool).await, UNITS, "the operator's won");
    deliver(
        &pool,
        "evt_lost",
        "charge.dispute.closed",
        dispute("dp_1", "lost"),
    )
    .await;
    assert_eq!(check_ledger(&pool).await, 0, "Stripe's lost wins");
    // Stripe's close is final: neither an operator nor a late event moves it.
    deliver(
        &pool,
        "evt_late",
        "charge.dispute.updated",
        dispute("dp_1", "won"),
    )
    .await;
    assert_eq!(check_ledger(&pool).await, 0);

    // The other direction: the operator read `lost`, Stripe says `won`.
    let pool = closed_by_the_operator(DisputeStatus::Lost).await;
    assert_eq!(check_ledger(&pool).await, 0);
    deliver(
        &pool,
        "evt_won",
        "charge.dispute.closed",
        dispute("dp_1", "won"),
    )
    .await;
    assert_eq!(check_ledger(&pool).await, UNITS);
}

#[tokio::test]
async fn f5_an_unreadable_event_does_not_undo_an_operator_close() {
    let pool = closed_by_the_operator(DisputeStatus::Won).await;
    let mut unreadable = dispute("dp_1", "needs_response");
    unreadable.as_object_mut().unwrap().remove("livemode");
    deliver(&pool, "evt_again", "charge.dispute.updated", unreadable).await;
    let status: String = sqlx::query_scalar("SELECT status FROM topup_disputes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "won");
}

#[tokio::test]
async fn f6_a_dispute_before_the_binding_is_a_review_row() {
    let pool = memory_db().await;
    let opened = dispute("dp_1", "needs_response");
    deliver(&pool, "evt_d", "charge.dispute.created", opened).await;
    run_batch(&pool, &planned_lookup(&session("paid")))
        .await
        .unwrap();
    assert_eq!(check_ledger(&pool).await, 0, "withheld");
    assert!(needs_review(&pool).await, "and listed for the operator");
}
