//! M1 and M4: a refund or dispute takes the credit back, also when it
//! arrives before the completion; a failed refund is a notice.

use super::*;

fn completed() -> Vec<Statement> {
    planned(&topup_event(
        "evt_completed",
        "checkout.session.completed",
        session("paid"),
    ))
}

fn refunded(id: &str, amount: i64) -> Vec<Statement> {
    planned(&topup_event(id, "charge.refunded", refund(amount)))
}

fn disputed(id: &str, kind: &str, status: &str) -> Vec<Statement> {
    planned(&topup_event(id, kind, dispute("dp_1", status)))
}

#[tokio::test]
async fn m1_a_refund_before_the_completion_withholds_the_credit_in_every_order() {
    let deliveries = [
        vec![Unit::Batch(refunded("evt_refund", 500))],
        vec![Unit::Read, Unit::Batch(completed())],
        vec![
            Unit::Read,
            Unit::Batch(planned(&topup_event(
                "evt_async",
                "checkout.session.async_payment_succeeded",
                session("paid"),
            ))),
        ],
        vec![Unit::Batch(planned_lookup(&session("paid")))],
    ];
    let balances = every_interleaving(&deliveries).await;
    assert_eq!(balances.len(), 180);
    assert!(balances.iter().all(|balance| *balance == 0), "{balances:?}");
}

#[tokio::test]
async fn m1_the_refund_first_order_is_stored_by_payment_and_read_at_completion() {
    let pool = memory_db().await;
    run_batch(&pool, &refunded("evt_refund", 500))
        .await
        .unwrap();
    assert_eq!(check_ledger(&pool).await, 0);
    let results = run_batch(&pool, &completed()).await.unwrap();
    assert_eq!(
        results[2].len(),
        1,
        "the completion still binds the payment"
    );
    assert!(results.last().unwrap().is_empty(), "and writes no credit");
    let state: String = sqlx::query_scalar("SELECT state FROM topup_purchases")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, "paid");
    assert_eq!(check_ledger(&pool).await, 0);
}

#[tokio::test]
async fn partial_refunds_reverse_the_refunded_share_once_in_any_order() {
    // 200 of 500 refunded: 40 of 100 units go back; then 500 of 500: all.
    let deliveries = [
        vec![Unit::Batch(completed())],
        vec![Unit::Batch(refunded("evt_refund_200", 200))],
        vec![Unit::Batch(refunded("evt_refund_200", 200))],
    ];
    let balances = every_interleaving(&deliveries).await;
    assert!(
        balances.iter().all(|balance| *balance == 60),
        "{balances:?}"
    );
    let deliveries = [
        vec![Unit::Batch(completed())],
        vec![Unit::Batch(refunded("evt_refund_200", 200))],
        vec![Unit::Batch(refunded("evt_refund_500", 500))],
    ];
    let balances = every_interleaving(&deliveries).await;
    assert!(balances.iter().all(|balance| *balance == 0), "{balances:?}");
}

#[tokio::test]
async fn f7_a_refund_share_is_rounded_for_the_merchant() {
    // 100 units for 500 minor units: 1 minor unit refunded is 0.2 units,
    // 6 are 1.2 units. The share taken back is rounded up, never down.
    for (refunded_minor, balance) in [(1, 99), (6, 98), (499, 0)] {
        let pool = memory_db().await;
        run_batch(&pool, &completed()).await.unwrap();
        run_batch(&pool, &refunded("evt_refund", refunded_minor))
            .await
            .unwrap();
        assert_eq!(check_ledger(&pool).await, balance, "{refunded_minor}");
    }
}

#[tokio::test]
async fn m4_an_open_dispute_withdraws_the_credit_and_a_won_dispute_restores_it() {
    let pool = memory_db().await;
    run_batch(&pool, &completed()).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
    let opened = disputed("evt_dispute", "charge.dispute.created", "needs_response");
    let reversal = run_batch(&pool, &opened).await.unwrap();
    assert_eq!(reversal.last().unwrap().len(), 1);
    assert_eq!(check_ledger(&pool).await, 0);
    assert!(needs_review(&pool).await, "a dispute asks for the operator");
    run_batch(&pool, &opened).await.unwrap();
    assert_eq!(check_ledger(&pool).await, 0, "a retry changes nothing");
    let won = disputed("evt_won", "charge.dispute.closed", "won");
    run_batch(&pool, &won).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
    // A late "created" after the close cannot reopen the dispute.
    run_batch(&pool, &opened).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
}

#[tokio::test]
async fn m4_a_lost_dispute_keeps_the_credit_withdrawn_in_every_order() {
    let deliveries = [
        vec![Unit::Batch(completed())],
        vec![Unit::Batch(disputed(
            "evt_dispute",
            "charge.dispute.created",
            "needs_response",
        ))],
        vec![Unit::Batch(disputed(
            "evt_lost",
            "charge.dispute.closed",
            "lost",
        ))],
    ];
    let balances = every_interleaving(&deliveries).await;
    assert!(balances.iter().all(|balance| *balance == 0), "{balances:?}");
}

#[tokio::test]
async fn m4_a_failed_refund_is_a_notice_and_never_restores_credit_by_itself() {
    let pool = memory_db().await;
    run_batch(&pool, &completed()).await.unwrap();
    run_batch(&pool, &refunded("evt_refund", 500))
        .await
        .unwrap();
    assert_eq!(check_ledger(&pool).await, 0);
    assert!(!needs_review(&pool).await);
    let failed = json!({"object": "refund", "id": "re_1", "amount": 500, "currency": "usd",
        "payment_intent": "pi_1", "status": "failed"});
    run_batch(
        &pool,
        &planned(&topup_event("evt_failed", "refund.failed", failed)),
    )
    .await
    .unwrap();
    assert_eq!(check_ledger(&pool).await, 0);
    assert!(needs_review(&pool).await, "the operator decides");
}

#[tokio::test]
async fn m2_an_unsupported_charge_of_our_payment_withholds_credit_and_flags_review() {
    let pool = memory_db().await;
    run_batch(&pool, &completed()).await.unwrap();
    let mut partial = refund(300);
    partial["amount_captured"] = json!(300);
    run_batch(
        &pool,
        &planned(&topup_event("evt_odd", "charge.refunded", partial)),
    )
    .await
    .unwrap();
    assert_eq!(check_ledger(&pool).await, 0);
    assert!(needs_review(&pool).await);
}

#[tokio::test]
async fn r_l2_an_operator_releases_a_held_credit_and_the_hold_is_listed() {
    use topup_payments::sql::{ChargeReview, SELECT_HELD_PURCHASES, release_charge_hold};
    let pool = memory_db().await;
    run_batch(&pool, &completed()).await.unwrap();
    // A dispute object without `livemode`: a shape the crate cannot read.
    let mut odd = dispute("dp_1", "needs_response");
    odd.as_object_mut().unwrap().remove("livemode");
    let raw = topup_event("evt_odd", "charge.dispute.created", odd);
    run_batch(&pool, &planned(&raw)).await.unwrap();
    assert_eq!(check_ledger(&pool).await, 0, "the credit is held");
    run_batch(&pool, &disputed("evt_won", "charge.dispute.closed", "won"))
        .await
        .unwrap();
    assert_eq!(
        check_ledger(&pool).await,
        0,
        "a won dispute alone does not release it"
    );
    let held = run(&pool, &Statement::new(SELECT_HELD_PURCHASES, Vec::new()))
        .await
        .unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].get::<String, _>("purchase_id"), "purchase_1");
    let review = ChargeReview {
        payment_id: "pi_1",
        currency: "usd",
        charged_minor: 500,
        refunded_minor: 0,
        decision_id: "ticket_17",
    };
    let release = release_charge_hold(review, NOW).unwrap().into_statements();
    let results = run_batch(&pool, &release).await.unwrap();
    assert_eq!(results.last().unwrap().len(), 1, "one ledger entry");
    assert_eq!(check_ledger(&pool).await, UNITS);
    // Repeating the release changes nothing; nothing is held any more.
    run_batch(&pool, &release).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
    let held = run(&pool, &Statement::new(SELECT_HELD_PURCHASES, Vec::new()))
        .await
        .unwrap();
    assert!(held.is_empty());
    // An open dispute still withholds the credit after a release.
    run_batch(
        &pool,
        &planned(&topup_event(
            "evt_d2",
            "charge.dispute.created",
            dispute("dp_2", "needs_response"),
        )),
    )
    .await
    .unwrap();
    assert_eq!(check_ledger(&pool).await, 0);
    let bad = ChargeReview {
        refunded_minor: 501,
        ..review
    };
    assert!(release_charge_hold(bad, NOW).is_err());
}
