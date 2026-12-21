//! Signed synthetic events and purchase rows for the fixture generator.

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use stripe_protocol::{Ownership, ReturnOrigin, SupportedVersion, verify_topup_event};
use topup_payments::{AtomicDecision, PreparePurchase, PurchaseRecord, decide, prepare_purchase};

pub(crate) const NOW: i64 = 1_800_000_000;
pub(crate) const SECRET: &[u8] = b"whsec_sqlite_reference_fixture";
pub(crate) const CREDIT_OWNER: Ownership<'static> = Ownership {
    metadata_key: "example_app",
    metadata_value: "rust_personal_payments_v1",
};
pub(crate) const PACK_OWNER: Ownership<'static> = Ownership {
    metadata_key: "other_app",
    metadata_value: "event_pack_payments_v1",
};

pub(crate) fn sign(raw: &[u8]) -> String {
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

pub(crate) fn purchase(
    id: &str,
    target: &str,
    customer: Option<&str>,
    amount: i64,
    product: &str,
    ownership: Ownership<'_>,
    metadata: BTreeMap<String, String>,
) -> PurchaseRecord {
    prepare_purchase(PreparePurchase {
        purchase_id: id,
        target_id: target,
        customer_id: customer,
        amount_minor: amount,
        currency: "usd",
        product_code: product,
        product_name: product,
        created_at: NOW,
        idempotency_key: &format!("idem_{id}"),
        livemode: false,
        origin: ReturnOrigin::ProductionHttps("https://fixture.example"),
        success_path: "/return?checkout=success",
        cancel_path: "/return?checkout=cancel",
        ownership,
        metadata,
    })
    .unwrap()
}

pub(crate) struct Event<'a> {
    pub(crate) id: &'a str,
    pub(crate) purchase: &'a str,
    pub(crate) target: &'a str,
    pub(crate) customer: Option<&'a str>,
    pub(crate) session: &'a str,
    pub(crate) payment: Option<&'a str>,
    pub(crate) amount: i64,
    pub(crate) kind: &'a str,
    pub(crate) status: &'a str,
    pub(crate) payment_status: &'a str,
}

pub(crate) fn raw_event(input: &Event<'_>, metadata: Value) -> Vec<u8> {
    json!({
        "object": "event",
        "id": input.id,
        "api_version": "2024-06-20",
        "livemode": false,
        "type": input.kind,
        "data": {"object": {
            "object": "checkout.session",
            "id": input.session,
            "metadata": metadata,
            "client_reference_id": input.target,
            "customer": input.customer,
            "payment_intent": input.payment,
            "amount_total": input.amount,
            "currency": "usd",
            "mode": "payment",
            "livemode": false,
            "status": input.status,
            "payment_status": input.payment_status
        }}
    })
    .to_string()
    .into_bytes()
}

pub(crate) fn marked_metadata(purchase: &str, ownership: Ownership<'_>) -> Value {
    let mut metadata = serde_json::Map::new();
    metadata.insert("purchase_id".into(), purchase.into());
    metadata.insert(
        ownership.metadata_key.into(),
        ownership.metadata_value.into(),
    );
    if ownership.metadata_key == CREDIT_OWNER.metadata_key {
        metadata.insert("account_kind".into(), "individual".into());
        metadata.insert("topup_source".into(), "checkout".into());
    }
    metadata.into()
}

pub(crate) fn verified_with_metadata(
    input: Event<'_>,
    metadata: Value,
    ownership: Ownership<'_>,
) -> stripe_protocol::VerifiedTopupEvent {
    let raw = raw_event(&input, metadata);
    verify_topup_event(
        &raw,
        &sign(&raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        ownership,
    )
    .unwrap()
}

pub(crate) fn verified(
    input: Event<'_>,
    ownership: Ownership<'_>,
) -> stripe_protocol::VerifiedTopupEvent {
    let metadata = marked_metadata(input.purchase, ownership);
    verified_with_metadata(input, metadata, ownership)
}

pub(crate) fn legacy_unmarked_pack_metadata(purchase: &str) -> Value {
    json!({"purchase_id": purchase})
}

pub(crate) fn foreign_pack_metadata(purchase: &str) -> Value {
    json!({
        "purchase_id": purchase,
        "other_app": "another_application"
    })
}

pub(crate) fn cross_consumer_metadata(purchase: &str) -> Value {
    json!({
        "purchase_id": purchase,
        "example_app": "rust_personal_payments_v1",
        "account_kind": "individual",
        "topup_source": "checkout"
    })
}

pub(crate) fn paid_decision(
    purchase: &PurchaseRecord,
    input: Event<'_>,
    ownership: Ownership<'_>,
) -> AtomicDecision {
    decide(Some(purchase), &verified(input, ownership)).unwrap()
}

pub(crate) fn decision_with_metadata(
    purchase: &PurchaseRecord,
    input: Event<'_>,
    metadata: Value,
    ownership: Ownership<'_>,
) -> AtomicDecision {
    decide(
        Some(purchase),
        &verified_with_metadata(input, metadata, ownership),
    )
    .unwrap()
}
