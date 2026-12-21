//! Emits decisions produced through the public Rust interfaces. The Python
//! SQLite reference adapter consumes these JSON lines; it does not recreate
//! verification or reconciliation decisions.

#![allow(
    clippy::unwrap_used,
    reason = "a fixture generator fails loudly on an unexpected error; that is the intent"
)]

mod emit;
mod fixture;

use emit::{emit_decision, emit_purchase};
use fixture::{
    CREDIT_OWNER, Event, NOW, PACK_OWNER, SECRET, cross_consumer_metadata, decision_with_metadata,
    foreign_pack_metadata, legacy_unmarked_pack_metadata, paid_decision, purchase, sign,
};
use serde_json::json;
use std::collections::BTreeMap;
use stripe_protocol::{SupportedVersion, verify_topup_event};
use topup_payments::PurchaseState;

fn main() {
    let fixtures = [
        purchase(
            "purchase_credit",
            "target_purchase_credit",
            Some("cus_credit"),
            500,
            "credit_pack_500",
            CREDIT_OWNER,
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
            "event_pack_1",
            PACK_OWNER,
            BTreeMap::new(),
        ),
        purchase(
            "purchase_pack_1",
            "purchase_pack_1",
            None,
            900,
            "event_pack_1",
            PACK_OWNER,
            BTreeMap::new(),
        ),
        purchase(
            "purchase_pack_10",
            "purchase_pack_10",
            None,
            2_000,
            "event_pack_10",
            PACK_OWNER,
            BTreeMap::new(),
        ),
        purchase(
            "purchase_pack_50",
            "purchase_pack_50",
            None,
            3_000,
            "event_pack_50",
            PACK_OWNER,
            BTreeMap::new(),
        ),
    ];
    for purchase in &fixtures {
        emit_purchase(purchase);
    }

    let credit = &fixtures[0];
    emit_decision(
        "rollback_then_retry",
        &paid_decision(
            credit,
            Event {
                id: "evt_credit_first",
                purchase: &credit.purchase_id,
                target: &credit.target_id,
                customer: credit.customer_id.as_deref(),
                session: "cs_credit",
                payment: Some("pi_shared_conflict"),
                amount: credit.amount_minor,
                kind: "checkout.session.completed",
                status: "complete",
                payment_status: "paid",
            },
            CREDIT_OWNER,
        ),
    );
    emit_decision(
        "distinct_event_same_purchase",
        &paid_decision(
            credit,
            Event {
                id: "evt_credit_second",
                purchase: &credit.purchase_id,
                target: &credit.target_id,
                customer: credit.customer_id.as_deref(),
                session: "cs_credit",
                payment: Some("pi_shared_conflict"),
                amount: credit.amount_minor,
                kind: "checkout.session.async_payment_succeeded",
                status: "complete",
                payment_status: "paid",
            },
            CREDIT_OWNER,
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
            PACK_OWNER,
        ),
    );

    for (index, name) in [
        (2, "event_pack_1"),
        (3, "event_pack_10"),
        (4, "event_pack_50"),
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
                PACK_OWNER,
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
        PACK_OWNER,
    );
    emit_decision("mismatched_verified_fact", &mismatch);

    let mut paid = fixtures[2].clone();
    paid.state = PurchaseState::Paid;
    paid.session_id = Some("cs_event_pack_1".into());
    paid.payment_id = Some("pi_event_pack_1".into());
    emit_decision(
        "late_failure_preserves_paid",
        &paid_decision(
            &paid,
            Event {
                id: "evt_late_failure",
                purchase: &paid.purchase_id,
                target: &paid.target_id,
                customer: None,
                session: "cs_event_pack_1",
                payment: Some("pi_event_pack_1"),
                amount: paid.amount_minor,
                kind: "checkout.session.async_payment_failed",
                status: "complete",
                payment_status: "unpaid",
            },
            PACK_OWNER,
        ),
    );

    let pack = &fixtures[2];
    for (name, id, metadata) in [
        (
            "source_unmarked_pack_event",
            "evt_source_unmarked_pack",
            legacy_unmarked_pack_metadata(&pack.purchase_id),
        ),
        (
            "cross_consumer_marker",
            "evt_cross_consumer_marker",
            cross_consumer_metadata(&pack.purchase_id),
        ),
        (
            "foreign_pack_marker",
            "evt_foreign_pack_marker",
            foreign_pack_metadata(&pack.purchase_id),
        ),
    ] {
        emit_decision(
            name,
            &decision_with_metadata(
                pack,
                Event {
                    id,
                    purchase: &pack.purchase_id,
                    target: &pack.target_id,
                    customer: None,
                    session: &format!("cs_{name}"),
                    payment: Some(&format!("pi_{name}")),
                    amount: pack.amount_minor,
                    kind: "checkout.session.completed",
                    status: "complete",
                    payment_status: "paid",
                },
                metadata,
                PACK_OWNER,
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
                "other_app": "event_pack_payments_v1"
            },
            "client_reference_id": "purchase_pack_1",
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
        PACK_OWNER,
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
