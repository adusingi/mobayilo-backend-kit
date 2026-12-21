//! Contract tests of the public API: safe retry, fact binding and the atomic
//! seam, with payloads signed at test time.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use stripe_protocol::{Ownership, ReturnOrigin, SupportedVersion, verify_topup_event};
use topup_payments::{
    AtomicStore, CheckoutAction, Effect, Mismatch, PreparePurchase, PurchaseRecord, PurchaseState,
    RecordReason, SAFE_RETRY_SECONDS, apply_atomically, checkout_action, decide, prepare_purchase,
};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_topup_public_contract";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "topup_contract",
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
        product_name: "Contract product",
        created_at: NOW,
        idempotency_key: "idem_purchase_contract",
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
        Some("idem_purchase_contract")
    );
    assert_eq!(purchase.canonical_request.version.as_str(), "2024-06-20");
    assert_eq!(purchase.amount_minor, 500);
    assert!(matches!(
        checkout_action(&purchase, NOW).unwrap(),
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
    let first = match checkout_action(&purchase, NOW + SAFE_RETRY_SECONDS - 1).unwrap() {
        CheckoutAction::SendSameRequest(request) => request,
        action => panic!("unexpected action: {action:?}"),
    };
    assert!(std::ptr::eq(first, &purchase.canonical_request));
    assert_eq!(
        checkout_action(&purchase, NOW + SAFE_RETRY_SECONDS).unwrap(),
        CheckoutAction::Reconcile
    );
    assert!(checkout_action(&purchase, NOW - 1).is_err());
    assert!(checkout_action(&purchase, i64::MAX).is_err());
}

#[test]
fn customer_binding_is_explicit_for_both_consumers() {
    let credit = prepared(Some("cus_contract"), "credit_pack_500", 500);
    let pack = prepared(None, "event_pack_1", 900);
    let owned_customer = session_event(
        "evt_customer",
        json!("cus_contract"),
        500,
        "target_contract",
        "complete",
        "paid",
    );
    assert!(matches!(
        decide(Some(&credit), &owned_customer).unwrap().effect,
        Effect::Credit { .. }
    ));
    assert_eq!(
        decide(Some(&pack), &owned_customer).unwrap().effect,
        Effect::Reject(Mismatch::Customer)
    );

    let absent_customer = session_event(
        "evt_absent_customer",
        Value::Null,
        900,
        "target_contract",
        "complete",
        "paid",
    );
    assert!(matches!(
        decide(Some(&pack), &absent_customer).unwrap().effect,
        Effect::Credit { .. }
    ));
}

#[test]
fn mismatched_verified_facts_never_credit_and_paid_never_moves_backwards() {
    let mut purchase = prepared(None, "event_pack_1", 900);
    let mismatch = session_event(
        "evt_mismatch",
        Value::Null,
        900,
        "another_target",
        "complete",
        "paid",
    );
    assert_eq!(
        decide(Some(&purchase), &mismatch).unwrap().effect,
        Effect::Reject(Mismatch::Target)
    );

    purchase.state = PurchaseState::Paid;
    purchase.session_id = Some("cs_contract".into());
    purchase.payment_id = Some("pi_contract".into());
    let late_pending = session_event(
        "evt_late_pending",
        Value::Null,
        900,
        "target_contract",
        "complete",
        "unpaid",
    );
    assert_eq!(
        decide(Some(&purchase), &late_pending).unwrap().effect,
        Effect::RecordOnly(RecordReason::PreservePaid)
    );
}

#[derive(Default)]
struct RecordingStore {
    calls: usize,
}

impl AtomicStore<u64> for RecordingStore {
    type Error = ();
    type Outcome = usize;

    fn apply_atomic(
        &mut self,
        _decision: &topup_payments::AtomicDecision,
        _grant: Option<&u64>,
    ) -> Result<Self::Outcome, Self::Error> {
        self.calls += 1;
        Ok(self.calls)
    }
}

#[test]
fn public_adapter_seam_is_one_atomic_call_with_application_grant() {
    let purchase = prepared(None, "event_pack_10", 2_000);
    let event = session_event(
        "evt_atomic",
        Value::Null,
        2_000,
        "target_contract",
        "complete",
        "paid",
    );
    let decision = decide(Some(&purchase), &event).unwrap();
    let mut store = RecordingStore::default();
    assert!(apply_atomically(&mut store, &decision, None::<&u64>).is_err());
    assert_eq!(store.calls, 0);
    assert_eq!(
        apply_atomically(&mut store, &decision, Some(&10)).unwrap(),
        1
    );
    assert_eq!(store.calls, 1);
}
