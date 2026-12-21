//! Tests for the findings of the second-round payments review (R-M1, R-L1).

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use stripe_protocol::{Ignored, Ownership, SupportedVersion, TopupFact, verify_topup_event};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_recheck_fixes_secret";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "example_app",
};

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

fn fact(kind: &str, object: Value) -> Result<TopupFact, stripe_protocol::Error> {
    let raw = json!({"object": "event", "id": "evt_recheck", "api_version": "2024-06-20",
        "livemode": false, "type": kind, "data": {"object": object}})
    .to_string()
    .into_bytes();
    let version = SupportedVersion::Checkout2024_06_20;
    verify_topup_event(&raw, &sign(&raw), &[SECRET], NOW, version, OWNER)
        .map(|event| event.fact().clone())
}

#[test]
fn r_m1_an_owned_session_that_is_not_a_topup_is_ignored() {
    let subscription = json!({"object": "checkout.session", "id": "cs_sub",
        "mode": "subscription", "metadata": {"application_owner": "example_app"},
        "client_reference_id": "user_1", "customer": "cus_1", "payment_intent": null,
        "subscription": "sub_1", "amount_total": 1500, "currency": "usd",
        "livemode": false, "status": "complete", "payment_status": "paid", "url": null});
    for kind in ["checkout.session.completed", "checkout.session.expired"] {
        assert_eq!(
            fact(kind, subscription.clone()).unwrap(),
            TopupFact::Ignored(Ignored::NotTopup)
        );
    }
    let mut no_purchase = subscription.clone();
    no_purchase["mode"] = json!("payment");
    assert_eq!(
        fact("checkout.session.completed", no_purchase.clone()).unwrap(),
        TopupFact::Ignored(Ignored::NotTopup)
    );
    // A top-up session of this application that cannot be read stays an
    // error: that is our own fault and must be retried.
    no_purchase["metadata"]["purchase_id"] = json!("purchase_1");
    no_purchase["amount_total"] = json!(-1);
    assert!(fact("checkout.session.completed", no_purchase).is_err());
}

#[test]
fn r_n2_statements_say_whether_d1_binds_their_integers_exactly() {
    use stripe_protocol::sql::{MAX_SAFE_INTEGER, Statement, Value};
    let statement = |number: i64| Statement::new("SELECT ?1, ?2", vec![number.into(), Value::Null]);
    assert!(statement(MAX_SAFE_INTEGER).safe_for_d1());
    assert!(statement(-MAX_SAFE_INTEGER).safe_for_d1());
    assert!(!statement(MAX_SAFE_INTEGER + 1).safe_for_d1());
    assert!(!statement(i64::MIN).safe_for_d1());
}
