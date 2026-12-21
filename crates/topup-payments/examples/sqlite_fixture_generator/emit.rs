//! JSON-line output consumed by the SQLite reference adapter.

use serde_json::json;
use topup_payments::{AtomicDecision, Effect, PurchaseRecord, RecordReason};

pub(crate) fn emit_purchase(purchase: &PurchaseRecord) {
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

pub(crate) fn effect(decision: &AtomicDecision) -> (&'static str, Option<i64>) {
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

pub(crate) fn emit_decision(name: &str, decision: &AtomicDecision) {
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

/// Emits the product-to-units mapping of the synthetic consumers.
pub(crate) fn emit_consumer_mappings() {
    // Consumer mapping facts are emitted for the reference adapter, never as
    // reusable-core constants.
    for (product, units) in [
        ("credit_pack_500", 500),
        ("event_pack_1", 1),
        ("event_pack_10", 10),
        ("event_pack_50", 50),
    ] {
        println!(
            "{}",
            json!({"type": "consumer_mapping", "product": product, "units": units})
        );
    }
}
