//! Tests for the findings of the third-round payments review (P-L3, P-N1).

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use stripe_protocol::{ChargeChange, Ownership, SupportedVersion, TopupFact, verify_topup_event};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_hardening_secret";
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
    let raw = json!({"object": "event", "id": "evt_hardening", "api_version": "2024-06-20",
        "livemode": false, "type": kind, "data": {"object": object}})
    .to_string()
    .into_bytes();
    let version = SupportedVersion::Checkout2024_06_20;
    verify_topup_event(&raw, &sign(&raw), &[SECRET], NOW, version, OWNER)
        .map(|event| event.fact().clone())
}

#[test]
fn p_l3_an_unreadable_dispute_is_a_dispute_fact_with_its_id() {
    let dispute = json!({"object": "dispute", "id": "dp_1", "amount": 500,
        "currency": "usd", "payment_intent": "pi_1", "status": "needs_response"});
    let TopupFact::Charge(created) = fact("charge.dispute.created", dispute.clone()).unwrap()
    else {
        panic!("a charge fact");
    };
    let id = Some("dp_1".to_owned());
    assert_eq!(
        created.change,
        ChargeChange::UnsupportedDispute { dispute_id: id }
    );
    let mut no_id = dispute;
    no_id.as_object_mut().unwrap().remove("id");
    let TopupFact::Charge(closed) = fact("charge.dispute.closed", no_id).unwrap() else {
        panic!("a charge fact");
    };
    assert_eq!(
        closed.change,
        ChargeChange::UnsupportedDispute { dispute_id: None }
    );
}

#[test]
fn p_n1_statement_debug_prints_no_bound_value() {
    use stripe_protocol::sql::{Statement, Value};
    let body = "metadata%5Bnote%5D=person%40example.com";
    let statement = Statement::new(
        "SELECT ?1, ?2, ?3",
        vec![body.into(), 7_654_321.into(), Value::Null],
    );
    let printed = format!("{statement:?}");
    assert!(printed.contains("SELECT ?1, ?2, ?3"), "{printed}");
    assert!(
        !printed.contains("person") && !printed.contains("7654321"),
        "{printed}"
    );
    assert!(!format!("{:?}", Value::from(body)).contains("person"));
}
