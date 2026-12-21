//! Native reference driver: raw-event classification or public lifecycle decision out.
//! The SQLite qualification classifies before subscription I/O, then requests a
//! full decision while its write transaction is held.

use serde_json::{Value, json};
use std::io::{self, Read};
use subscription_payments::{
    CurrentState, ExpectedSubscription, LifecycleEffect, Status, VERSION, decide_lifecycle,
    parse_authenticated_subscription, verify_lifecycle_event,
};

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, io::Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(format!("missing string {key}")))
}

fn dokomaps_grants_access(status: Status) -> bool {
    matches!(status, Status::Active | Status::Trialing)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let document: Value = serde_json::from_str(&input)?;
    let mode = document
        .get("mode")
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| invalid("mode must be a string"))
        })
        .transpose()?
        .unwrap_or("decide");
    if !matches!(mode, "classify" | "decide") {
        return Err(invalid("mode must be classify or decide").into());
    }
    let expected_value = document
        .get("expected")
        .ok_or_else(|| invalid("missing expected subscription"))?;
    let expected = ExpectedSubscription {
        customer_id: text(expected_value, "customer_id")?,
        user_id: text(expected_value, "user_id")?,
        price_id: text(expected_value, "price_id")?,
        livemode: expected_value
            .get("livemode")
            .and_then(Value::as_bool)
            .ok_or_else(|| invalid("missing livemode"))?,
    };
    let raw = serde_json::to_vec(
        document
            .get("event")
            .ok_or_else(|| invalid("missing event"))?,
    )?;
    let secret = text(&document, "secret")?.as_bytes();
    let signature = text(&document, "signature")?;
    let now = document
        .get("now")
        .and_then(Value::as_i64)
        .ok_or_else(|| invalid("missing now"))?;
    let event = verify_lifecycle_event(&raw, signature, &[secret], now, VERSION, expected)?;
    if mode == "classify" {
        let output = match event.incoming() {
            None => json!({"classification": "inert"}),
            Some(incoming) => json!({
                "classification": "recognized",
                "event": {
                    "id": event.id(),
                    "digest": event.digest()
                },
                "incoming": {
                    "subscription_id": incoming.subscription_id,
                    "customer_id": incoming.customer_id,
                    "user_id": incoming.user_id,
                    "price_id": incoming.price_id,
                    "livemode": incoming.livemode
                }
            }),
        };
        println!("{output}");
        return Ok(());
    }
    if !event.recognized() {
        println!("{}", json!({"effect": "inert"}));
        return Ok(());
    }
    let latest_raw = serde_json::to_vec(
        document
            .get("latest")
            .ok_or_else(|| invalid("missing latest"))?,
    )?;
    let latest = parse_authenticated_subscription(&latest_raw, VERSION, expected)?;
    let current = document
        .get("current")
        .filter(|value| !value.is_null())
        .map(|value| {
            serde_json::to_vec(value)
                .map_err(|_| subscription_payments::Error::InvalidProviderFact)
                .and_then(|raw| parse_authenticated_subscription(&raw, VERSION, expected))
        })
        .transpose()?;
    let local_id = match document.get("local_subscription_id") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_str()
                .ok_or_else(|| invalid("local_subscription_id must be a string"))?,
        ),
    };
    let current_state = match local_id {
        None if current.is_none() => CurrentState::NoLocalSubscription,
        Some(id) if id == latest.subscription_id && current.is_none() => {
            CurrentState::IncomingIsCurrent
        }
        Some(id)
            if current
                .as_ref()
                .is_some_and(|fact| fact.subscription_id == id) =>
        {
            CurrentState::Replacement {
                current: current
                    .as_ref()
                    .ok_or_else(|| invalid("replacement requires current provider fact"))?,
            }
        }
        Some(_) => {
            return Err(invalid("current provider fact does not match local identity").into());
        }
        None => return Err(invalid("current provider fact has no local identity").into()),
    };
    let decision = decide_lifecycle(&event, &latest, current_state)?;
    let output = match decision {
        None => json!({"effect": "inert"}),
        Some(decision) => {
            let (effect, reason, state) = match decision.effect {
                LifecycleEffect::Apply(fact) => (
                    "apply",
                    None,
                    Some(json!({
                        "subscription_id": fact.subscription_id,
                        "customer_id": fact.customer_id,
                        "user_id": fact.user_id,
                        "price_id": fact.price_id,
                        "status": fact.status.as_str(),
                        "created": fact.created,
                        "trial_start": fact.trial_start,
                        "trial_end": fact.trial_end,
                        "current_period_end": fact.current_period_end,
                        "cancel_at_period_end": fact.cancel_at_period_end,
                        "grants_access": dokomaps_grants_access(fact.status)
                    })),
                ),
                LifecycleEffect::RecordOnly(reason) => {
                    ("record_only", Some(format!("{reason:?}")), None)
                }
            };
            json!({
                "effect": effect,
                "reason": reason,
                "receipt": {
                    "id": decision.receipt.id,
                    "digest": decision.receipt.digest,
                    "event_type": decision.receipt.event_type,
                    "event_created": decision.receipt.event_created
                },
                "state": state
            })
        }
    };
    println!("{output}");
    Ok(())
}
