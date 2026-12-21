//! Fact binding, atomicity and the webhook answers. The first three tests
//! moved here from `topup-payments` (they used the removed `decide` and
//! `AtomicStore`); they keep their names and now run the SQL.

use super::*;
use crate::handle_topup_webhook;
use stripe_protocol::Answer;

async fn state(pool: &SqlitePool, purchase: &str) -> (String, i64, bool) {
    let row = sqlx::query(
        "SELECT state, granted_units, needs_review FROM topup_purchases WHERE purchase_id = ?1",
    )
    .bind(purchase)
    .fetch_one(pool)
    .await
    .unwrap();
    (row.get(0), row.get(1), row.get::<i64, _>(2) == 1)
}

#[tokio::test]
async fn customer_binding_is_explicit_for_both_consumers() {
    let pool = memory_db().await;
    let mut with_customer = purchase();
    with_customer.purchase_id = "purchase_2".into();
    with_customer.idempotency_key = "example_app_topup_purchase_2".into();
    with_customer.customer_id = Some("cus_2".into());
    crate::insert_purchase(&pool, &with_customer).await.unwrap();
    let paid = |purchase: &str, session: &str, payment: &str, customer: Value| {
        let mut object = super::session("paid");
        object["metadata"]["purchase_id"] = json!(purchase);
        object["id"] = json!(session);
        object["payment_intent"] = json!(payment);
        object["customer"] = customer;
        planned(&topup_event(
            &format!("evt_{session}"),
            "checkout.session.completed",
            object,
        ))
    };
    // A customer on the session but none on the row: flagged, no credit.
    run_batch(&pool, &paid("purchase_1", "cs_a", "pi_a", json!("cus_2")))
        .await
        .unwrap();
    assert_eq!(
        state(&pool, "purchase_1").await,
        ("pending".into(), 0, true)
    );
    // The row's customer matches: credit.
    run_batch(&pool, &paid("purchase_2", "cs_b", "pi_b", json!("cus_2")))
        .await
        .unwrap();
    assert_eq!(
        state(&pool, "purchase_2").await,
        ("paid".into(), UNITS, false)
    );
    // No customer on either side: credit.
    run_batch(&pool, &paid("purchase_1", "cs_c", "pi_c", Value::Null))
        .await
        .unwrap();
    assert_eq!(
        state(&pool, "purchase_1").await,
        ("paid".into(), UNITS, true)
    );
}

#[tokio::test]
async fn mismatched_verified_facts_never_credit_and_paid_never_moves_backwards() {
    let pool = memory_db().await;
    for (field, value) in [
        ("client_reference_id", json!("another_target")),
        ("amount_total", json!(400)),
        ("currency", json!("eur")),
    ] {
        let mut object = session("paid");
        object[field] = value;
        run_batch(
            &pool,
            &planned(&topup_event(
                "evt_bad",
                "checkout.session.completed",
                object,
            )),
        )
        .await
        .unwrap();
        assert_eq!(
            state(&pool, "purchase_1").await,
            ("pending".into(), 0, true),
            "{field}"
        );
    }
    let paid = planned(&topup_event(
        "evt_paid",
        "checkout.session.completed",
        session("paid"),
    ));
    run_batch(&pool, &paid).await.unwrap();
    for (id, kind, object) in [
        (
            "evt_late_pending",
            "checkout.session.completed",
            session("pending"),
        ),
        (
            "evt_late_failed",
            "checkout.session.async_payment_failed",
            session("pending"),
        ),
        (
            "evt_late_expired",
            "checkout.session.expired",
            session("expired"),
        ),
    ] {
        run_batch(&pool, &planned(&topup_event(id, kind, object)))
            .await
            .unwrap();
        assert_eq!(state(&pool, "purchase_1").await.0, "paid", "{id}");
    }
    // A paid fact of another PaymentIntent for the same purchase: refused.
    let mut other = session("paid");
    other["payment_intent"] = json!("pi_other");
    run_batch(
        &pool,
        &planned(&topup_event(
            "evt_other",
            "checkout.session.completed",
            other,
        )),
    )
    .await
    .unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
}

#[tokio::test]
async fn public_adapter_seam_is_one_atomic_call_with_application_grant() {
    let pool = memory_db().await;
    let mut batch = planned(&topup_event(
        "evt_atomic",
        "checkout.session.completed",
        session("paid"),
    ));
    batch.push(Statement::new(
        "INSERT INTO no_such_table VALUES (1)",
        Vec::new(),
    ));
    assert!(run_batch(&pool, &batch).await.is_err());
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM topup_receipts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(receipts, 0, "a failed batch writes nothing");
    assert_eq!(
        state(&pool, "purchase_1").await,
        ("pending".into(), 0, false)
    );
    // The same event, delivered again after the failure, credits once.
    batch.pop();
    run_batch(&pool, &batch).await.unwrap();
    assert_eq!(check_ledger(&pool).await, UNITS);
}

#[tokio::test]
async fn the_endpoint_answers_reject_for_forgeries_accept_for_others_retry_for_our_faults() {
    let db = file_db(1).await;
    let pool = &db.pools[0];
    let raw = topup_event("evt_1", "checkout.session.completed", session("paid"));
    let forged = handle_topup_webhook(pool, &raw, "t=1,v1=00", &[SECRET], OWNER, NOW).await;
    assert_eq!(forged.answer, Answer::Reject);
    let mut foreign = session("paid");
    foreign["metadata"]["application_owner"] = json!("another_app");
    for raw in [
        topup_event("evt_foreign", "checkout.session.completed", foreign),
        topup_event("evt_invoice", "invoice.paid", json!({"object": "invoice"})),
        topup_event("evt_legacy", "charge.refunded", json!({"object": "charge"})),
    ] {
        let result = handle_topup_webhook(pool, &raw, &sign(&raw), &[SECRET], OWNER, NOW).await;
        assert_eq!(result.answer, Answer::Accept);
    }
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM topup_receipts")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(receipts, 0, "events that are not ours store nothing");
    pool.close().await;
    let down = handle_topup_webhook(pool, &raw, &sign(&raw), &[SECRET], OWNER, NOW).await;
    assert_eq!(down.answer, Answer::Retry);
}

#[tokio::test]
async fn an_owned_payment_for_a_missing_purchase_row_is_listed_for_review() {
    let pool = memory_db().await;
    let mut object = session("paid");
    object["metadata"]["purchase_id"] = json!("purchase_lost");
    object["id"] = json!("cs_lost");
    object["payment_intent"] = json!("pi_lost");
    let batch = planned(&topup_event(
        "evt_lost",
        "checkout.session.completed",
        object,
    ));
    run_batch(&pool, &batch).await.unwrap();
    let rows = run(
        &pool,
        &Statement::new(sql::SELECT_RECEIPT_REVIEW, Vec::new()),
    )
    .await
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<String, _>("purchase_id"), "purchase_lost");
    assert_eq!(check_ledger(&pool).await, 0);
}

#[tokio::test]
async fn r_n2_the_adapter_refuses_an_integer_that_d1_would_round() {
    let pool = memory_db().await;
    let too_big = Statement::new("SELECT ?1", vec![(1_i64 << 53).into()]);
    assert_eq!(
        run(&pool, &too_big).await.err(),
        Some(crate::StorageError::Unavailable)
    );
    assert!(run_batch(&pool, &[too_big]).await.is_err());
}

#[tokio::test]
async fn a_split_batch_that_lost_a_credit_is_listed_for_review() {
    let pool = memory_db().await;
    let raw = topup_event(
        "evt_completed",
        "checkout.session.completed",
        session("paid"),
    );
    let statements = planned(&raw);
    // A wrong adapter runs the statements one by one and stops before the
    // ledger entry: `granted_units` moved, the ledger did not.
    for statement in &statements[..statements.len() - 1] {
        run(&pool, statement).await.unwrap();
    }
    assert!(needs_review(&pool).await);
}
