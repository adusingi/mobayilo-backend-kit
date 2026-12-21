//! Contract tests of the public API, with payloads signed at test time.
//! Shared fixtures live here; the tests are grouped by module.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod checkout;
mod lifecycle;
mod requests;

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use stripe_protocol::SupportedVersion;
use subscription_payments::*;

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_subscription_contract_secret";
const EXPECTED: ExpectedSubscription<'static> = ExpectedSubscription {
    customer_id: "cus_user",
    user_id: "user_42",
    price_id: "price_pro",
    livemode: false,
};

fn subscription(id: &str, status: &str, created: i64) -> Value {
    json!({
        "object": "subscription",
        "id": id,
        "customer": "cus_user",
        "metadata": {"user_id": "user_42"},
        "livemode": false,
        "created": created,
        "status": status,
        "trial_start": if status == "trialing" { Some(NOW - 100) } else { None },
        "trial_end": if status == "trialing" { Some(NOW + 604800) } else { None },
        "cancel_at_period_end": false,
        "items": {"data": [{
            "quantity": 1,
            "price": {"id": "price_pro"},
            "current_period_end": NOW + 2_592_000
        }]}
    })
}

fn event(id: &str, kind: &str, created: i64, object: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "object": "event",
        "id": id,
        "api_version": "2026-08-26.dahlia",
        "created": created,
        "livemode": false,
        "type": kind,
        "data": {"object": object}
    }))
    .unwrap()
}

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

fn parse(value: &Value) -> SubscriptionFact {
    parse_authenticated_subscription(&serde_json::to_vec(value).unwrap(), VERSION, EXPECTED)
        .unwrap()
}

fn verified(id: &str, kind: &str, created: i64, object: Value) -> VerifiedLifecycleEvent {
    let raw = event(id, kind, created, object);
    verify_lifecycle_event(&raw, &sign(&raw), &[SECRET], NOW, VERSION, EXPECTED).unwrap()
}

fn checkout(trial_days: Option<u16>, key: &str) -> CheckoutRequest<'_> {
    CheckoutRequest {
        customer_id: "cus_user",
        user_id: "user_42",
        price_id: "price_pro",
        currency: "usd",
        trial_days,
        success_url: "https://app.example/billing?checkout=success",
        cancel_url: "https://app.example/billing?checkout=cancel",
        idempotency_key: key,
    }
}
