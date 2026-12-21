//! Contract tests of the public API, with payloads signed at test time.
//! Shared fixtures live here; the tests are grouped by module.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod checkout;
mod lifecycle;
mod recheck_fixes;
mod requests;
mod review_fixes;

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use stripe_protocol::{Ownership, ReturnOrigin, SupportedVersion};
use subscription_payments::*;

const NOW: i64 = 1_800_000_000;
const SECRET: &[u8] = b"whsec_subscription_contract_secret";
const OWNER: Ownership<'static> = Ownership {
    metadata_key: "application_owner",
    metadata_value: "example_app",
};
const ORIGIN: ReturnOrigin<'static> = ReturnOrigin::ProductionHttps("https://app.example");
const BINDING: CustomerBinding<'static> = CustomerBinding {
    customer_id: "cus_user",
    user_id: "user_42",
    livemode: false,
    revision: 0,
};
const PRICES: &[&str] = &["price_pro"];

fn subscription(id: &str, status: &str, created: i64) -> Value {
    json!({
        "object": "subscription",
        "id": id,
        "customer": "cus_user",
        "metadata": {"user_id": "user_42", "application_owner": "example_app"},
        "livemode": false,
        "created": created,
        "status": status,
        "trial_start": if status == "trialing" { Some(NOW - 100) } else { None },
        "trial_end": if status == "trialing" { Some(NOW + 604800) } else { None },
        "cancel_at_period_end": false,
        "items": {"data": [{
            "quantity": 1,
            "price": {"id": "price_pro"},
            "current_period_start": NOW - 100,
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

/// The host's own lookup of the subscription: the only way to a fresh state.
fn fetch(value: &Value) -> Result<FetchedSubscription, Error> {
    let id = value["id"].as_str().unwrap();
    let request = subscription_lookup_request(id).unwrap();
    parse_subscription_from_own_stripe_call(&serde_json::to_vec(value).unwrap(), &request, OWNER)
}

fn parse(value: &Value) -> SubscriptionFact {
    fetch(value).unwrap().fact().clone()
}

fn verify(raw: &[u8]) -> Result<SubscriptionEvent, Error> {
    verify_subscription_event(raw, &sign(raw), &[SECRET], NOW, OWNER)
}

fn verified(id: &str, kind: &str, created: i64, object: Value) -> VerifiedLifecycleEvent {
    match verify(&event(id, kind, created, object)).unwrap() {
        SubscriptionEvent::Lifecycle(event) => event,
        SubscriptionEvent::Ignored(reason) => panic!("ignored: {reason:?}"),
    }
}

/// The decision for `event` with the fresh state `value`.
fn decide(event: &VerifiedLifecycleEvent, value: &Value) -> LifecycleOutcome {
    decide_lifecycle(event, Some(BINDING), &fetch(value).unwrap(), PRICES, NOW).unwrap()
}

/// The status that an `Apply` outcome stores.
fn applied_status(outcome: &LifecycleOutcome) -> Option<String> {
    let LifecycleOutcome::Apply(batch) = outcome else {
        return None;
    };
    match &batch.statements()[0].params()[4] {
        sql::Value::Text(status) => Some(status.clone()),
        _ => None,
    }
}

fn checkout(trial_days: Option<u16>, attempt: &str) -> CheckoutRequest<'_> {
    CheckoutRequest {
        customer_id: "cus_user",
        user_id: "user_42",
        price_id: "price_pro",
        currency: "usd",
        trial_days,
        origin: ORIGIN,
        success_path: "/billing?checkout=success",
        cancel_path: "/billing?checkout=cancel",
        ownership: OWNER,
        attempt_id: attempt,
    }
}

fn history(items: Vec<SubscriptionFact>) -> CompleteHistory {
    CompleteHistory::after_last_page("cus_user", items, 1, false).unwrap()
}
