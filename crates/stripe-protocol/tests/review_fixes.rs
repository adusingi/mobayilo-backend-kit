//! Tests for the findings of the payments security review (M2, M4, L1, L2,
//! L4, N2, N3), with payloads signed at test time.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use stripe_protocol::{
    Answer, ChargeChange, Checkout, DisputeStatus, Error, ExpectedCheckoutRequest, Ignored,
    Ownership, ReturnOrigin, SupportedVersion, TopupFact, check_secrets, checkout_request,
    checkout_request_matches, idempotency_key, parse_session_from_own_stripe_call,
    session_lookup_request, verify_envelope, verify_topup_event,
};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_review_fixes_secret";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "example_app",
};
const ORIGIN: ReturnOrigin<'static> = ReturnOrigin::ProductionHttps("https://app.example");

fn sign(raw: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET).unwrap();
    mac.update(format!("{NOW}.").as_bytes());
    mac.update(raw);
    let hex: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("t={NOW},v1={hex}")
}

fn event(kind: &str, object: Value) -> Vec<u8> {
    json!({"object": "event", "id": "evt_fix", "api_version": "2024-06-20",
        "livemode": false, "type": kind, "data": {"object": object}})
    .to_string()
    .into_bytes()
}

fn fact(kind: &str, object: Value) -> TopupFact {
    let raw = event(kind, object);
    let verified = verify_topup_event(
        &raw,
        &sign(&raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        OWNER,
    );
    verified.unwrap().fact().clone()
}

fn charge(payment_intent: Value, captured: i64, refunded: i64) -> Value {
    json!({"object": "charge", "livemode": false, "paid": true, "captured": true,
        "amount": 500, "amount_captured": captured, "amount_refunded": refunded,
        "currency": "usd", "payment_intent": payment_intent})
}

#[test]
fn m2_foreign_or_unsupported_charge_refunds_are_not_errors() {
    assert_eq!(
        fact("charge.refunded", charge(Value::Null, 500, 500)),
        TopupFact::Ignored(Ignored::NoPayment)
    );
    let TopupFact::Charge(partial) = fact("charge.refunded", charge(json!("pi_other"), 300, 300))
    else {
        panic!("a partly captured charge with a PaymentIntent is a charge fact");
    };
    assert_eq!(partial.change, ChargeChange::Unsupported);
    let mut foreign = charge(json!("pi_other"), 500, 500);
    foreign["metadata"] = json!({"application_owner": "another_app"});
    assert_eq!(
        fact("charge.refunded", foreign),
        TopupFact::Ignored(Ignored::NotOwned)
    );
    let TopupFact::Charge(ours) = fact("charge.refunded", charge(json!("pi_ours"), 500, 200))
    else {
        panic!("a refund is a charge fact");
    };
    assert_eq!(ours.payment_id, "pi_ours");
    assert_eq!(
        ours.change,
        ChargeChange::Refunded {
            currency: "usd".into(),
            charged_minor: 500,
            refunded_minor: 200
        }
    );
}

#[test]
fn m4_disputes_and_failed_refunds_are_typed_facts() {
    let dispute = |status: &str| {
        json!({"object": "dispute", "id": "dp_1", "livemode": false, "amount": 500,
            "currency": "usd", "charge": "ch_1", "payment_intent": "pi_1", "status": status})
    };
    for (kind, status, expected) in [
        (
            "charge.dispute.created",
            "needs_response",
            DisputeStatus::Open,
        ),
        ("charge.dispute.closed", "won", DisputeStatus::Won),
        ("charge.dispute.closed", "lost", DisputeStatus::Lost),
        (
            "charge.dispute.closed",
            "warning_closed",
            DisputeStatus::InquiryClosed,
        ),
        (
            "charge.dispute.updated",
            "a_new_status",
            DisputeStatus::Open,
        ),
    ] {
        let TopupFact::Charge(fact) = fact(kind, dispute(status)) else {
            panic!("{kind} is a charge fact");
        };
        assert!(
            matches!(fact.change, ChargeChange::Dispute { status, .. } if status == expected),
            "{kind} {status}"
        );
    }
    let refund = |status: &str| {
        json!({"object": "refund", "id": "re_1", "amount": 500, "currency": "usd",
            "payment_intent": "pi_1", "status": status})
    };
    let TopupFact::Charge(failed) = fact("refund.failed", refund("failed")) else {
        panic!("a failed refund is a charge fact");
    };
    assert!(matches!(
        failed.change,
        ChargeChange::RefundFailed {
            amount_minor: 500,
            ..
        }
    ));
    assert_eq!(
        fact("refund.updated", refund("succeeded")),
        TopupFact::Ignored(Ignored::EventType)
    );
}

fn session(id: &str, purchase: &str) -> Vec<u8> {
    json!({"object": "checkout.session", "id": id, "mode": "payment",
        "metadata": {"purchase_id": purchase, "application_owner": "example_app"},
        "client_reference_id": "target_1", "customer": null, "payment_intent": "pi_1",
        "amount_total": 500, "currency": "usd", "livemode": false,
        "status": "complete", "payment_status": "paid", "url": null})
    .to_string()
    .into_bytes()
}

fn request(purchase: &str) -> stripe_protocol::Request {
    checkout_request(Checkout {
        purchase_id: purchase,
        target_id: "target_1",
        customer_id: None,
        amount_minor: 500,
        currency: "usd",
        product_name: "Pack",
        origin: ORIGIN,
        success_path: "/done",
        cancel_path: "/cancel",
        ownership: OWNER,
        metadata: BTreeMap::new(),
    })
    .unwrap()
}

#[test]
fn l1_a_lookup_must_answer_the_request_the_host_sent() {
    let lookup = session_lookup_request("cs_1").unwrap();
    let parsed =
        parse_session_from_own_stripe_call(&session("cs_1", "purchase_1"), &lookup, OWNER).unwrap();
    assert!(parsed.id().starts_with("lookup_"));
    assert_eq!(parsed.fact().session_id, "cs_1");
    assert!(matches!(
        parse_session_from_own_stripe_call(&session("cs_other", "purchase_1"), &lookup, OWNER),
        Err(Error::Identity)
    ));
    let creation = request("purchase_1");
    assert!(
        parse_session_from_own_stripe_call(&session("cs_9", "purchase_1"), &creation, OWNER)
            .is_ok()
    );
    assert!(matches!(
        parse_session_from_own_stripe_call(&session("cs_9", "purchase_2"), &creation, OWNER),
        Err(Error::Identity)
    ));
}

#[test]
fn l2_the_stored_request_check_covers_every_written_field() {
    let expected = || ExpectedCheckoutRequest {
        purchase_id: "purchase_1",
        target_id: "target_1",
        customer_id: None,
        amount_minor: 500,
        currency: "usd",
        ownership: OWNER,
        origin: ORIGIN,
    };
    let good = request("purchase_1");
    assert!(checkout_request_matches(&good, expected()));
    for (from, to) in [
        (
            "application_owner%5D=example_app",
            "application_owner%5D=app_b",
        ),
        ("quantity%5D=1", "quantity%5D=10"),
        (
            "https%3A%2F%2Fapp.example%2Fdone",
            "https%3A%2F%2Fevil.example%2Fdone",
        ),
        ("mode=payment", "mode=payment&allow_promotion_codes=true"),
        ("name%5D=Pack", "name%5D="),
    ] {
        let mut tampered = good.clone();
        assert!(tampered.body.contains(from), "{from}");
        tampered.body = tampered.body.replace(from, to);
        assert!(!checkout_request_matches(&tampered, expected()), "{to}");
    }
}

#[test]
fn l4_idempotency_keys_name_the_application_and_the_attempt() {
    assert_eq!(
        idempotency_key(OWNER, "topup", "purchase_1").unwrap(),
        "example_app_topup_purchase_1"
    );
    assert_eq!(
        request("purchase_1").idempotency_key.as_deref(),
        Some("example_app_topup_purchase_1")
    );
    assert!(idempotency_key(OWNER, "topup", "bad id").is_err());
}

#[test]
fn n2_debug_prints_no_body_and_no_object() {
    let mut with_email = request("purchase_1");
    with_email
        .body
        .push_str("&customer_email=someone%40example.com");
    assert!(!format!("{with_email:?}").contains("example.com"));
    let raw = event(
        "checkout.session.completed",
        json!({"email": "someone@example.com"}),
    );
    let envelope = verify_envelope(
        &raw,
        &sign(&raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
    )
    .unwrap();
    assert!(!format!("{envelope:?}").contains("someone"));
}

#[test]
fn n3_one_bad_secret_does_not_stop_rotation_and_errors_say_how_to_answer() {
    let raw = event("invoice.paid", json!({}));
    let header = sign(&raw);
    let version = SupportedVersion::Checkout2024_06_20;
    assert!(verify_envelope(&raw, &header, &[b"short", SECRET], NOW, version).is_ok());
    let only_bad = verify_envelope(&raw, &header, &[b"short"], NOW, version);
    assert_eq!(only_bad.unwrap_err(), Error::InvalidInput);
    assert!(check_secrets(&[b"short", SECRET]).is_err());
    assert!(check_secrets(&[SECRET]).is_ok());
    let forged = verify_envelope(&raw, "t=1,v1=00", &[SECRET], NOW, version);
    assert_eq!(forged.unwrap_err().answer(), Answer::Reject);
    assert_eq!(Error::InvalidInput.answer(), Answer::Retry);
    assert_eq!(Error::Envelope.answer(), Answer::Retry);
}
