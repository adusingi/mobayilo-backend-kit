//! Contract tests of the public API: request building, signature checks and
//! top-up facts, with payloads signed at test time.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::BTreeMap;
use stripe_protocol::{
    Checkout, Error, Ownership, ReturnOrigin, SupportedVersion, TopupFact,
    authenticated_account_id, checkout_request, parse_session_from_own_stripe_call,
    session_lookup_request, verify_envelope, verify_topup_event,
};

const NOW: i64 = 1_800_000_000;
const CURRENT: &[u8] = b"whsec_current_contract_secret";
const PREVIOUS: &[u8] = b"whsec_previous_contract_secret";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "shared_topup_fixture",
};

fn sign(raw: &[u8], secret: &[u8], timestamp: i64) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).unwrap();
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(raw);
    let signature = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("t={timestamp},v1={signature}")
}

fn event(owner: Value) -> Vec<u8> {
    json!({
        "object": "event",
        "id": "evt_contract",
        "api_version": "2024-06-20",
        "livemode": false,
        "type": "checkout.session.completed",
        "data": {"object": {
            "object": "checkout.session",
            "id": "cs_contract",
            "metadata": owner,
            "client_reference_id": "target_contract",
            "customer": "cus_contract",
            "payment_intent": "pi_contract",
            "amount_total": 500,
            "currency": "usd",
            "mode": "payment",
            "livemode": false,
            "status": "complete",
            "payment_status": "paid"
        }}
    })
    .to_string()
    .into_bytes()
}

#[test]
fn request_has_one_explicit_version_and_local_http_requires_opt_in() {
    let build = |origin| {
        checkout_request(Checkout {
            purchase_id: "purchase_contract",
            target_id: "target_contract",
            customer_id: None,
            amount_minor: 900,
            currency: "usd",
            product_name: "One event",
            origin,
            success_path: "/return?checkout=success",
            cancel_path: "/return?checkout=cancel",
            ownership: OWNER,
            metadata: BTreeMap::new(),
        })
    };
    let production = build(ReturnOrigin::ProductionHttps("https://app.example")).unwrap();
    assert_eq!(production.version.as_str(), "2024-06-20");
    assert!(production.body.contains("purchase_id%5D=purchase_contract"));
    assert!(
        production
            .body
            .contains("application_owner%5D=shared_topup_fixture")
    );
    assert!(build(ReturnOrigin::ProductionHttps("http://127.0.0.1:8787")).is_err());
    assert!(
        build(ReturnOrigin::ExplicitLocalLoopbackHttp(
            "http://127.0.0.1:8787"
        ))
        .is_ok()
    );
    assert!(
        build(ReturnOrigin::ExplicitLocalLoopbackHttp(
            "http://example.com:8787"
        ))
        .is_err()
    );
}

#[test]
fn ownership_cannot_overwrite_purchase_identity_but_consumer_markers_work() {
    let build = |ownership| {
        checkout_request(Checkout {
            purchase_id: "purchase_reserved_owner",
            target_id: "target_reserved_owner",
            customer_id: None,
            amount_minor: 900,
            currency: "usd",
            product_name: "One event",
            origin: ReturnOrigin::ProductionHttps("https://app.example"),
            success_path: "/return?checkout=success",
            cancel_path: "/return?checkout=cancel",
            ownership,
            metadata: BTreeMap::new(),
        })
    };

    assert!(matches!(
        build(Ownership {
            metadata_key: "purchase_id",
            metadata_value: "replacement_identity",
        }),
        Err(Error::InvalidInput)
    ));

    let request = build(Ownership {
        metadata_key: "example_app",
        metadata_value: "rust_personal_payments_v1",
    })
    .unwrap();
    assert!(
        request
            .body
            .contains("purchase_id%5D=purchase_reserved_owner")
    );
    assert!(
        request
            .body
            .contains("example_app%5D=rust_personal_payments_v1")
    );
}

#[test]
fn raw_body_rotation_timestamp_and_schema_are_verified() {
    let raw = event(json!({
        "purchase_id": "purchase_contract",
        "application_owner": "shared_topup_fixture"
    }));
    let header = sign(&raw, PREVIOUS, NOW);
    let verified = verify_envelope(
        &raw,
        &header,
        &[CURRENT, PREVIOUS],
        NOW,
        SupportedVersion::Checkout2024_06_20,
    )
    .unwrap();
    assert_eq!(verified.id(), "evt_contract");
    assert_eq!(verified.version().as_str(), "2024-06-20");
    assert!(
        verify_envelope(
            &raw,
            &header,
            &[CURRENT],
            NOW,
            SupportedVersion::Checkout2024_06_20,
        )
        .is_err()
    );
    assert!(
        verify_envelope(
            &raw,
            &header,
            &[PREVIOUS],
            NOW + 301,
            SupportedVersion::Checkout2024_06_20,
        )
        .is_err()
    );

    let wrong_schema = String::from_utf8(raw)
        .unwrap()
        .replace("2024-06-20", "2025-03-31")
        .into_bytes();
    assert!(matches!(
        verify_envelope(
            &wrong_schema,
            &sign(&wrong_schema, CURRENT, NOW),
            &[CURRENT],
            NOW,
            SupportedVersion::Checkout2024_06_20,
        ),
        Err(Error::Envelope)
    ));
}

#[test]
fn subscription_variant_cannot_widen_topup_parsing() {
    let raw = event(json!({
        "purchase_id": "purchase_contract",
        "application_owner": "shared_topup_fixture"
    }));
    assert!(matches!(
        verify_topup_event(
            &raw,
            &sign(&raw, CURRENT, NOW),
            &[CURRENT],
            NOW,
            SupportedVersion::Subscription2026_08_26Dahlia,
            OWNER,
        ),
        Err(Error::Envelope)
    ));
    let lookup =
        serde_json::to_vec(&serde_json::from_slice::<Value>(&raw).unwrap()["data"]["object"])
            .unwrap();
    // The lookup parser takes the request it answers; a request that names
    // the subscription version cannot widen it either.
    let mut request = session_lookup_request("cs_contract").unwrap();
    assert!(parse_session_from_own_stripe_call(&lookup, &request, OWNER).is_ok());
    request.version = SupportedVersion::Subscription2026_08_26Dahlia;
    assert!(matches!(
        parse_session_from_own_stripe_call(&lookup, &request, OWNER),
        Err(Error::Envelope)
    ));
}

#[test]
fn foreign_is_inert_but_malformed_owned_fact_fails() {
    let foreign = event(json!({
        "purchase_id": 17,
        "application_owner": "another_application"
    }));
    let verified = verify_topup_event(
        &foreign,
        &sign(&foreign, CURRENT, NOW),
        &[CURRENT],
        NOW,
        SupportedVersion::Checkout2024_06_20,
        OWNER,
    )
    .unwrap();
    assert!(matches!(verified.fact(), TopupFact::Ignored(_)));

    let owned = event(json!({
        "purchase_id": 17,
        "application_owner": "shared_topup_fixture"
    }));
    assert!(matches!(
        verify_topup_event(
            &owned,
            &sign(&owned, CURRENT, NOW),
            &[CURRENT],
            NOW,
            SupportedVersion::Checkout2024_06_20,
            OWNER,
        ),
        Err(Error::Identity)
    ));
}

#[test]
fn mode_mismatch_and_account_shape_are_rejected() {
    let mut value: Value = serde_json::from_slice(&event(json!({
        "purchase_id": "purchase_contract",
        "application_owner": "shared_topup_fixture"
    })))
    .unwrap();
    value["data"]["object"]["livemode"] = json!(true);
    let raw = value.to_string().into_bytes();
    assert!(matches!(
        verify_topup_event(
            &raw,
            &sign(&raw, CURRENT, NOW),
            &[CURRENT],
            NOW,
            SupportedVersion::Checkout2024_06_20,
            OWNER,
        ),
        Err(Error::Mode)
    ));

    assert_eq!(
        authenticated_account_id(br#"{"object":"account","id":"acct_owned"}"#).unwrap(),
        "acct_owned"
    );
    assert!(authenticated_account_id(br#"{"object":"account","id":"cus_wrong"}"#).is_err());
}
