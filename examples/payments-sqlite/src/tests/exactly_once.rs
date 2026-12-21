//! H1: one payment is credited at most once, whatever reaches the database:
//! Stripe retries, two event types for one payment, the host's own lookup,
//! in any order, interleaved or in parallel.

use super::*;
use crate::handle_topup_webhook;
use stripe_protocol::Answer;

fn completed() -> Vec<u8> {
    topup_event(
        "evt_completed",
        "checkout.session.completed",
        session("paid"),
    )
}

fn async_succeeded() -> Vec<u8> {
    topup_event(
        "evt_async",
        "checkout.session.async_payment_succeeded",
        session("paid"),
    )
}

#[tokio::test]
async fn h1_a_stripe_retry_credits_once() {
    let db = file_db(1).await;
    let pool = &db.pools[0];
    let raw = completed();
    let mut credits = Vec::new();
    for _ in 0..3 {
        let result = handle_topup_webhook(pool, &raw, &sign(&raw), &[SECRET], OWNER, NOW).await;
        assert_eq!(result.answer, Answer::Accept);
        credits.extend(result.ledger);
    }
    assert_eq!(credits.len(), 1, "one ledger entry for three deliveries");
    assert_eq!(credits[0].units, UNITS);
    assert_eq!(check_ledger(pool).await, UNITS);
}

#[tokio::test]
async fn h1_two_event_types_and_a_lookup_for_one_payment_credit_once_in_every_order() {
    let deliveries = [
        vec![Unit::Read, Unit::Batch(planned(&completed()))],
        vec![Unit::Read, Unit::Batch(planned(&async_succeeded()))],
        vec![Unit::Read, Unit::Batch(planned_lookup(&session("paid")))],
    ];
    let balances = every_interleaving(&deliveries).await;
    assert_eq!(
        balances.len(),
        90,
        "all interleavings of three two-unit deliveries"
    );
    assert!(balances.iter().all(|balance| *balance == UNITS));
}

#[tokio::test]
async fn h1_an_api_lookup_racing_the_webhook_and_its_retries_credits_once() {
    let db = file_db(6).await;
    let raw = completed();
    let header = sign(&raw);
    let webhook =
        |index: usize| handle_topup_webhook(&db.pools[index], &raw, &header, &[SECRET], OWNER, NOW);
    let pools = &db.pools;
    let lookup = |index: usize| async move {
        let request = stripe_protocol::session_lookup_request("cs_1").unwrap();
        let body = session("paid").to_string().into_bytes();
        let parsed =
            stripe_protocol::parse_session_from_own_stripe_call(&body, &request, OWNER).unwrap();
        crate::apply_session_lookup(&pools[index], &parsed, NOW)
            .await
            .unwrap()
    };
    let async_raw = async_succeeded();
    let async_header = sign(&async_raw);
    let (a, b, c, d, e, f) = tokio::join!(
        webhook(0),
        webhook(1),
        lookup(2),
        lookup(3),
        handle_topup_webhook(
            &db.pools[4],
            &async_raw,
            &async_header,
            &[SECRET],
            OWNER,
            NOW
        ),
        webhook(5),
    );
    let entries = [a.ledger, b.ledger, c, d, e.ledger, f.ledger].concat();
    assert_eq!(entries.len(), 1, "exactly one credit: {entries:?}");
    assert_eq!(check_ledger(&db.pools[0]).await, UNITS);
}

#[tokio::test]
async fn h1_a_pending_then_paid_payment_credits_once_and_paid_never_moves_back() {
    let pending = topup_event(
        "evt_pending",
        "checkout.session.completed",
        session("pending"),
    );
    let late_expired = topup_event("evt_late", "checkout.session.expired", session("expired"));
    let deliveries = [
        vec![Unit::Batch(planned(&pending))],
        vec![Unit::Batch(planned(&async_succeeded()))],
        vec![Unit::Batch(planned(&late_expired))],
        vec![Unit::Batch(planned(&completed()))],
    ];
    let balances = every_interleaving(&deliveries).await;
    assert_eq!(balances.len(), 24);
    assert!(balances.iter().all(|balance| *balance == UNITS));
}
