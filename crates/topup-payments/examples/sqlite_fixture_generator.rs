//! Emits decisions produced through the public Rust interfaces. The Python
//! SQLite reference adapter consumes these JSON lines; it does not recreate
//! verification or reconciliation decisions.

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use stripe_protocol::{Ownership, ReturnOrigin, SupportedVersion, verify_topup_event};
use topup_payments::{
    AtomicDecision, Effect, PreparePurchase, PurchaseRecord, PurchaseState, RecordReason, decide,
    prepare_purchase,
};

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_sqlite_reference_fixture";
const MOBAYILO_OWNER: Ownership<'static> = Ownership {
    metadata_key: "mobayilo_application",
    metadata_value: "rust_personal_payments_v1",
};
const ALIGN_OWNER: Ownership<'static> = Ownership {
    metadata_key: "align_application",
    metadata_value: "event_pack_payments_v1",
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

fn purchase(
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

struct Event<'a> {
    id: &'a str,
    purchase: &'a str,
    target: &'a str,
    customer: Option<&'a str>,
    session: &'a str,
    payment: Option<&'a str>,
    amount: i64,
    kind: &'a str,
    status: &'a str,
    payment_status: &'a str,
}

fn raw_event(input: &Event<'_>, metadata: Value) -> Vec<u8> {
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

fn marked_metadata(purchase: &str, ownership: Ownership<'_>) -> Value {
    let mut metadata = serde_json::Map::new();
    metadata.insert("purchase_id".into(), purchase.into());
    metadata.insert(
        ownership.metadata_key.into(),
        ownership.metadata_value.into(),
    );
    if ownership.metadata_key == MOBAYILO_OWNER.metadata_key {
        metadata.insert("account_kind".into(), "individual".into());
        metadata.insert("topup_source".into(), "checkout".into());
    }
    metadata.into()
}

fn verified_with_metadata(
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

fn verified(input: Event<'_>, ownership: Ownership<'_>) -> stripe_protocol::VerifiedTopupEvent {
    let metadata = marked_metadata(input.purchase, ownership);
    verified_with_metadata(input, metadata, ownership)
}

fn legacy_unmarked_align_metadata(purchase: &str) -> Value {
    json!({"purchase_id": purchase})
}

fn foreign_align_metadata(purchase: &str) -> Value {
    json!({
        "purchase_id": purchase,
        "align_application": "another_application"
    })
}

fn cross_consumer_metadata(purchase: &str) -> Value {
    json!({
        "purchase_id": purchase,
        "mobayilo_application": "rust_personal_payments_v1",
        "account_kind": "individual",
        "topup_source": "checkout"
    })
}

fn emit_purchase(purchase: &PurchaseRecord) {
    println!(
        "{}",
        json!({
            "type": "purchase",
            "id": purchase.purchase_id,
            "target": purchase.target_id,
            "customer": purchase.customer_id,
            "amount": purchase.amount_minor,
            "currency": purchase.currency,
            "product": purchase.product_code,
            "state": "pending",
            "request_body": purchase.canonical_request.body
        })
    );
}

fn effect(decision: &AtomicDecision) -> (&'static str, Option<i64>) {
    match decision.effect {
        Effect::Credit { .. } => ("credit", None),
        Effect::MarkPending => ("pending", None),
        Effect::MarkFailed => ("failed", None),
        Effect::MarkExpired => ("expired", None),
        Effect::RefundNotice { refunded_minor, .. } => ("refund_notice", Some(refunded_minor)),
        Effect::RecordOnly(RecordReason::PreservePaid) => ("preserve_paid", None),
        Effect::RecordOnly(_) => ("record_only", None),
        Effect::Reject(_) => ("reject", None),
    }
}

fn emit_decision(name: &str, decision: &AtomicDecision) {
    let (effect, refunded) = effect(decision);
    println!(
        "{}",
        json!({
            "type": "decision",
            "name": name,
            "receipt": decision.receipt.id,
            "digest": decision.receipt.digest,
            "purchase": decision.claim.as_ref().map(|claim| claim.purchase_id.as_str()),
            "session": decision.claim.as_ref().and_then(|claim| claim.session_id.as_deref()),
            "payment": decision.claim.as_ref().and_then(|claim| claim.payment_id.as_deref()),
            "effect": effect,
            "product": match &decision.effect {
                Effect::Credit { product_code } => Some(product_code.as_str()),
                _ => None,
            },
            "refunded": refunded
        })
    );
}

fn paid_decision(
    purchase: &PurchaseRecord,
    input: Event<'_>,
    ownership: Ownership<'_>,
) -> AtomicDecision {
    decide(Some(purchase), &verified(input, ownership)).unwrap()
}

fn decision_with_metadata(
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

fn main() {
    let fixtures = [
        purchase(
            "purchase_mobayilo",
            "mrpc_purchase_mobayilo",
            Some("cus_mobayilo"),
            500,
            "mobayilo_calling_500",
            MOBAYILO_OWNER,
            BTreeMap::from([
                ("account_kind".into(), "individual".into()),
                ("topup_source".into(), "checkout".into()),
            ]),
        ),
        purchase(
            "purchase_conflict",
            "purchase_conflict",
            None,
            900,
            "align_pack_1",
            ALIGN_OWNER,
            BTreeMap::new(),
        ),
        purchase(
            "purchase_align_1",
            "purchase_align_1",
            None,
            900,
            "align_pack_1",
            ALIGN_OWNER,
            BTreeMap::new(),
        ),
        purchase(
            "purchase_align_10",
            "purchase_align_10",
            None,
            2_000,
            "align_pack_10",
            ALIGN_OWNER,
            BTreeMap::new(),
        ),
        purchase(
            "purchase_align_50",
            "purchase_align_50",
            None,
            3_000,
            "align_pack_50",
            ALIGN_OWNER,
            BTreeMap::new(),
        ),
    ];
    for purchase in &fixtures {
        emit_purchase(purchase);
    }

    let mob = &fixtures[0];
    emit_decision(
        "rollback_then_retry",
        &paid_decision(
            mob,
            Event {
                id: "evt_mobayilo_first",
                purchase: &mob.purchase_id,
                target: &mob.target_id,
                customer: mob.customer_id.as_deref(),
                session: "cs_mobayilo",
                payment: Some("pi_shared_conflict"),
                amount: mob.amount_minor,
                kind: "checkout.session.completed",
                status: "complete",
                payment_status: "paid",
            },
            MOBAYILO_OWNER,
        ),
    );
    emit_decision(
        "distinct_event_same_purchase",
        &paid_decision(
            mob,
            Event {
                id: "evt_mobayilo_second",
                purchase: &mob.purchase_id,
                target: &mob.target_id,
                customer: mob.customer_id.as_deref(),
                session: "cs_mobayilo",
                payment: Some("pi_shared_conflict"),
                amount: mob.amount_minor,
                kind: "checkout.session.async_payment_succeeded",
                status: "complete",
                payment_status: "paid",
            },
            MOBAYILO_OWNER,
        ),
    );
    let conflict = &fixtures[1];
    emit_decision(
        "payment_bound_to_another_purchase",
        &paid_decision(
            conflict,
            Event {
                id: "evt_payment_conflict",
                purchase: &conflict.purchase_id,
                target: &conflict.target_id,
                customer: None,
                session: "cs_conflict",
                payment: Some("pi_shared_conflict"),
                amount: conflict.amount_minor,
                kind: "checkout.session.completed",
                status: "complete",
                payment_status: "paid",
            },
            ALIGN_OWNER,
        ),
    );

    for (index, name) in [
        (2, "align_pack_1"),
        (3, "align_pack_10"),
        (4, "align_pack_50"),
    ] {
        let purchase = &fixtures[index];
        emit_decision(
            name,
            &paid_decision(
                purchase,
                Event {
                    id: &format!("evt_{name}"),
                    purchase: &purchase.purchase_id,
                    target: &purchase.target_id,
                    customer: None,
                    session: &format!("cs_{name}"),
                    payment: Some(&format!("pi_{name}")),
                    amount: purchase.amount_minor,
                    kind: "checkout.session.completed",
                    status: "complete",
                    payment_status: "paid",
                },
                ALIGN_OWNER,
            ),
        );
    }

    let mismatch = paid_decision(
        &fixtures[3],
        Event {
            id: "evt_mismatched_amount",
            purchase: &fixtures[3].purchase_id,
            target: &fixtures[3].target_id,
            customer: None,
            session: "cs_mismatch",
            payment: Some("pi_mismatch"),
            amount: 900,
            kind: "checkout.session.completed",
            status: "complete",
            payment_status: "paid",
        },
        ALIGN_OWNER,
    );
    emit_decision("mismatched_verified_fact", &mismatch);

    let mut paid = fixtures[2].clone();
    paid.state = PurchaseState::Paid;
    paid.session_id = Some("cs_align_pack_1".into());
    paid.payment_id = Some("pi_align_pack_1".into());
    emit_decision(
        "late_failure_preserves_paid",
        &paid_decision(
            &paid,
            Event {
                id: "evt_late_failure",
                purchase: &paid.purchase_id,
                target: &paid.target_id,
                customer: None,
                session: "cs_align_pack_1",
                payment: Some("pi_align_pack_1"),
                amount: paid.amount_minor,
                kind: "checkout.session.async_payment_failed",
                status: "complete",
                payment_status: "unpaid",
            },
            ALIGN_OWNER,
        ),
    );

    let align = &fixtures[2];
    for (name, id, metadata) in [
        (
            "source_unmarked_align_event",
            "evt_source_unmarked_align",
            legacy_unmarked_align_metadata(&align.purchase_id),
        ),
        (
            "cross_consumer_marker",
            "evt_cross_consumer_marker",
            cross_consumer_metadata(&align.purchase_id),
        ),
        (
            "foreign_align_marker",
            "evt_foreign_align_marker",
            foreign_align_metadata(&align.purchase_id),
        ),
    ] {
        emit_decision(
            name,
            &decision_with_metadata(
                align,
                Event {
                    id,
                    purchase: &align.purchase_id,
                    target: &align.target_id,
                    customer: None,
                    session: &format!("cs_{name}"),
                    payment: Some(&format!("pi_{name}")),
                    amount: align.amount_minor,
                    kind: "checkout.session.completed",
                    status: "complete",
                    payment_status: "paid",
                },
                metadata,
                ALIGN_OWNER,
            ),
        );
    }

    let malformed_raw = json!({
        "object": "event",
        "id": "evt_malformed_owned",
        "api_version": "2024-06-20",
        "livemode": false,
        "type": "checkout.session.completed",
        "data": {"object": {
            "object": "checkout.session",
            "id": "cs_malformed",
            "metadata": {
                "purchase_id": 17,
                "align_application": "event_pack_payments_v1"
            },
            "client_reference_id": "purchase_align_1",
            "customer": null,
            "payment_intent": "pi_malformed",
            "amount_total": 900,
            "currency": "usd",
            "mode": "payment",
            "livemode": false,
            "status": "complete",
            "payment_status": "paid"
        }}
    })
    .to_string()
    .into_bytes();
    let error = verify_topup_event(
        &malformed_raw,
        &sign(&malformed_raw),
        &[SECRET],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        ALIGN_OWNER,
    )
    .unwrap_err();
    println!(
        "{}",
        json!({
            "type": "verification_error",
            "name": "malformed_owned_fact",
            "error": format!("{error:?}")
        })
    );

    // Consumer mapping facts are emitted for the reference adapter, never as
    // reusable-core constants.
    for (product, units) in [
        ("mobayilo_calling_500", 500),
        ("align_pack_1", 1),
        ("align_pack_10", 10),
        ("align_pack_50", 50),
    ] {
        println!(
            "{}",
            json!({"type": "consumer_mapping", "product": product, "units": units})
        );
    }
}
