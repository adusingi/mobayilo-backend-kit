//! Contract tests of the public API: safe retry, the stored-request check and
//! the shape of the SQL contract, with payloads signed at test time. The
//! tests that run the SQL (fact binding, exactly-once credit, refunds) are in
//! `examples/payments-sqlite`, on a real SQLite database.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use stripe_protocol::{Ignored, Ownership, ReturnOrigin, SupportedVersion, verify_topup_event};
use topup_payments::sql::{self, Plan, plan_event};
use topup_payments::{
    CheckoutAction, Error, PreparePurchase, PurchaseRecord, PurchaseState, SAFE_RETRY_SECONDS,
    TopupConfig, checkout_action, prepare_purchase,
};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_topup_public_contract";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "topup_contract",
};
const CONFIG: TopupConfig<'static> = TopupConfig {
    ownership: OWNER,
    origin: ReturnOrigin::ProductionHttps("https://app.example"),
};

fn sign(raw: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET).unwrap();
    mac.update(format!("{NOW}.").as_bytes());
    mac.update(raw);
    let signature = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("t={NOW},v1={signature}")
}

fn prepared(customer_id: Option<&str>, product_code: &str, amount: i64) -> PurchaseRecord {
    prepare_purchase(PreparePurchase {
        purchase_id: "purchase_contract",
        target_id: "target_contract",
        customer_id,
        amount_minor: amount,
        currency: "usd",
        product_code,
        credit_units: 500,
        product_name: "Contract product",
        created_at: NOW,
        livemode: false,
        origin: ReturnOrigin::ProductionHttps("https://app.example"),
        success_path: "/checkout/success",
        cancel_path: "/checkout/cancel",
        ownership: OWNER,
        metadata: BTreeMap::new(),
    })
    .unwrap()
}

fn session_event(
    event_id: &str,
    customer: Value,
    amount: i64,
    target: &str,
    status: &str,
    payment_status: &str,
) -> stripe_protocol::VerifiedTopupEvent {
    let raw = json!({
        "object": "event",
        "id": event_id,
        "api_version": "2024-06-20",
        "livemode": false,
        "type": "checkout.session.completed",
        "data": {"object": {
            "object": "checkout.session",
            "id": "cs_contract",
            "metadata": {
                "purchase_id": "purchase_contract",
                "application_owner": "topup_contract"
            },
            "client_reference_id": target,
            "customer": customer,
            "payment_intent": "pi_contract",
            "amount_total": amount,
            "currency": "usd",
            "mode": "payment",
            "livemode": false,
            "status": status,
            "payment_status": payment_status
        }}
    })
    .to_string()
    .into_bytes();
    verify_topup_event(
        &raw,
        &sign(&raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        OWNER,
    )
    .unwrap()
}

#[test]
fn durable_identity_and_request_are_ready_before_send() {
    let purchase = prepared(Some("cus_contract"), "credit_pack_500", 500);
    assert_eq!(
        purchase.canonical_request.idempotency_key.as_deref(),
        Some("topup_contract_topup_purchase_contract")
    );
    assert_eq!(purchase.canonical_request.version.as_str(), "2024-06-20");
    assert_eq!(purchase.amount_minor, 500);
    assert!(matches!(
        checkout_action(&purchase, NOW, CONFIG).unwrap(),
        CheckoutAction::SendSameRequest(request)
            if std::ptr::eq(request, &purchase.canonical_request)
    ));
    // A success-looking browser path is only request configuration; it does
    // not change durable state and is not payment evidence.
    assert_eq!(purchase.state, PurchaseState::Pending);
}

#[test]
fn lost_response_reuses_exact_request_then_requires_reconciliation() {
    let purchase = prepared(None, "event_pack_1", 900);
    let first = match checkout_action(&purchase, NOW + SAFE_RETRY_SECONDS - 1, CONFIG).unwrap() {
        CheckoutAction::SendSameRequest(request) => request,
        action => panic!("unexpected action: {action:?}"),
    };
    assert!(std::ptr::eq(first, &purchase.canonical_request));
    assert_eq!(
        checkout_action(&purchase, NOW + SAFE_RETRY_SECONDS, CONFIG).unwrap(),
        CheckoutAction::Reconcile
    );
    assert!(checkout_action(&purchase, NOW - 1, CONFIG).is_err());
    assert!(checkout_action(&purchase, i64::MAX, CONFIG).is_err());
}

#[test]
fn l2_a_row_that_differs_from_its_stored_request_is_never_sent() {
    let good = prepared(None, "event_pack_1", 900);
    assert!(checkout_action(&good, NOW, CONFIG).is_ok());
    let mut amount = good.clone();
    amount.amount_minor = 100;
    let mut owner = good.clone();
    owner.canonical_request.body = owner
        .canonical_request
        .body
        .replace("topup_contract", "another_app");
    let mut quantity = good.clone();
    quantity.canonical_request.body = quantity
        .canonical_request
        .body
        .replace("quantity%5D=1", "quantity%5D=10");
    for row in [amount, owner, quantity] {
        assert_eq!(
            checkout_action(&row, NOW, CONFIG),
            Err(Error::InvalidCanonicalRequest)
        );
    }
    let other_origin = TopupConfig {
        ownership: OWNER,
        origin: ReturnOrigin::ProductionHttps("https://other.example"),
    };
    assert!(checkout_action(&good, NOW, other_origin).is_err());
}

#[test]
fn each_event_is_one_batch_ending_with_the_ledger_and_foreign_events_are_ignored() {
    let event = session_event(
        "evt_batch",
        Value::Null,
        900,
        "target_contract",
        "complete",
        "paid",
    );
    let Plan::Store(batch) = plan_event(&event, NOW).unwrap() else {
        panic!("an owned paid session is stored");
    };
    let texts: Vec<_> = batch.statements().iter().map(|s| s.sql()).collect();
    assert_eq!(
        texts,
        [
            sql::RECORD_RECEIPT,
            sql::FLAG_SESSION_MISMATCH,
            sql::APPLY_SESSION,
            sql::SETTLE,
            sql::RECORD_LEDGER
        ]
    );
    let raw = json!({"object": "event", "id": "evt_other", "api_version": "2024-06-20",
        "livemode": false, "type": "invoice.paid", "data": {"object": {}}})
    .to_string()
    .into_bytes();
    let other = verify_topup_event(
        &raw,
        &sign(&raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        OWNER,
    )
    .unwrap();
    assert_eq!(
        plan_event(&other, NOW).unwrap(),
        Plan::Ignore(Ignored::EventType)
    );
    assert!(plan_event(&event, -1).is_err());
}

#[test]
fn every_statement_binds_exactly_the_parameters_it_uses() {
    let purchase = prepared(None, "event_pack_1", 900);
    let event = session_event(
        "evt_params",
        Value::Null,
        900,
        "target_contract",
        "complete",
        "paid",
    );
    let Plan::Store(batch) = plan_event(&event, NOW).unwrap() else {
        panic!("stored");
    };
    let mut statements = batch.into_statements();
    statements.push(sql::insert_purchase(&purchase));
    statements.push(sql::select_balance("target_contract", "event_pack_1"));
    for statement in statements {
        assert_eq!(
            stripe_protocol::sql::highest_parameter(statement.sql()),
            statement.params().len(),
            "{}",
            statement.sql()
        );
    }
    assert_eq!(
        stripe_protocol::sql::highest_parameter(sql::SELECT_REVIEW),
        0
    );
}
