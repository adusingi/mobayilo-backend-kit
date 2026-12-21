//! P-L3: a dispute is stored even when its object cannot be read, and an
//! operator's release of a held credit is refused while a dispute of the
//! payment is open.

use super::*;
use topup_payments::sql::{ChargeReview, release_charge_hold};

const REVIEW: ChargeReview<'static> = ChargeReview {
    payment_id: "pi_1",
    currency: "usd",
    charged_minor: 500,
    refunded_minor: 0,
    decision_id: "ticket_1",
};

async fn deliver(pool: &SqlitePool, id: &str, kind: &str, object: Value) {
    run_batch(pool, &planned(&topup_event(id, kind, object)))
        .await
        .unwrap();
}

/// Runs the release batch; true when the release changed the charge row.
async fn release(pool: &SqlitePool) -> bool {
    let batch = release_charge_hold(REVIEW, NOW).unwrap();
    let results = run_batch(pool, batch.statements()).await.unwrap();
    !results[0].is_empty()
}

async fn paid() -> SqlitePool {
    let pool = memory_db().await;
    deliver(
        &pool,
        "evt_c",
        "checkout.session.completed",
        session("paid"),
    )
    .await;
    assert_eq!(check_ledger(&pool).await, UNITS);
    pool
}

async fn open_disputes(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM topup_disputes WHERE status = 'open'")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn p_l3_a_release_during_an_unreadable_open_dispute_is_refused() {
    let pool = paid().await;
    let mut odd = dispute("dp_1", "needs_response");
    odd.as_object_mut().unwrap().remove("livemode");
    deliver(&pool, "evt_d", "charge.dispute.created", odd).await;
    assert_eq!(check_ledger(&pool).await, 0, "held");
    assert_eq!(open_disputes(&pool).await, 1, "the dispute is stored");
    assert!(!release(&pool).await, "refused while the dispute is open");
    assert_eq!(check_ledger(&pool).await, 0);
    // The dispute closes in the merchant's favour (a readable event).
    deliver(
        &pool,
        "evt_won",
        "charge.dispute.closed",
        dispute("dp_1", "won"),
    )
    .await;
    assert_eq!(check_ledger(&pool).await, 0, "still held: unsupported");
    assert!(release(&pool).await);
    assert_eq!(check_ledger(&pool).await, UNITS);
    // A second release changes nothing.
    assert!(!release(&pool).await);
    assert_eq!(check_ledger(&pool).await, UNITS);
}

#[tokio::test]
async fn p_l3_a_dispute_without_a_readable_id_is_stored_and_resolved_by_the_operator() {
    use stripe_protocol::DisputeStatus;
    use topup_payments::sql::{DisputeReview, resolve_dispute};
    let pool = paid().await;
    let mut odd = dispute("dp_1", "needs_response");
    odd.as_object_mut().unwrap().remove("id");
    deliver(&pool, "evt_d", "charge.dispute.created", odd).await;
    assert_eq!(open_disputes(&pool).await, 1);
    assert!(!release(&pool).await);
    let dispute_id: String = sqlx::query_scalar("SELECT dispute_id FROM topup_disputes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(dispute_id, "unknown_evt_d", "named by its event");
    // The operator read the dispute in the dashboard: won.
    let review = DisputeReview {
        payment_id: "pi_1",
        dispute_id: &dispute_id,
        status: DisputeStatus::Won,
        decision_id: "ticket_2",
    };
    assert!(
        resolve_dispute(
            DisputeReview {
                status: DisputeStatus::Open,
                ..review
            },
            NOW
        )
        .is_err()
    );
    let batch = resolve_dispute(review, NOW).unwrap();
    run_batch(&pool, batch.statements()).await.unwrap();
    assert_eq!(open_disputes(&pool).await, 0);
    assert!(release(&pool).await);
    assert_eq!(check_ledger(&pool).await, UNITS);
}
