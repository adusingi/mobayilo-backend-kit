//! Parsing, signed lifecycle events and replacement rules.

use super::*;

#[test]
fn dahlia_parser_requires_item_level_period_and_exact_owned_configuration() {
    let value = subscription("sub_current", "active", NOW - 1000);
    let fact = parse(&value);
    assert_eq!(fact.current_period_end, NOW + 2_592_000);
    assert_eq!(fact.status, Status::Active);

    let mut old_shape = value.clone();
    old_shape["current_period_end"] = json!(NOW + 2_592_000);
    old_shape["items"]["data"][0]
        .as_object_mut()
        .unwrap()
        .remove("current_period_end");
    assert!(
        parse_authenticated_subscription(
            &serde_json::to_vec(&old_shape).unwrap(),
            VERSION,
            EXPECTED
        )
        .is_err()
    );
    assert!(matches!(
        parse_authenticated_subscription(
            &serde_json::to_vec(&value).unwrap(),
            SupportedVersion::Checkout2024_06_20,
            EXPECTED
        ),
        Err(Error::InvalidVersion)
    ));

    for mutation in ["customer", "user", "price", "quantity", "mode"] {
        let mut wrong = value.clone();
        match mutation {
            "customer" => wrong["customer"] = json!("cus_other"),
            "user" => wrong["metadata"]["user_id"] = json!("user_other"),
            "price" => wrong["items"]["data"][0]["price"]["id"] = json!("price_other"),
            "quantity" => wrong["items"]["data"][0]["quantity"] = json!(2),
            "mode" => wrong["livemode"] = json!(true),
            _ => unreachable!(),
        }
        assert!(
            parse_authenticated_subscription(
                &serde_json::to_vec(&wrong).unwrap(),
                VERSION,
                EXPECTED
            )
            .is_err(),
            "{mutation}"
        );
    }
}

#[test]
fn signed_lifecycle_kinds_are_recognized_and_unknown_is_inert() {
    for (index, kind) in [
        "customer.subscription.created",
        "customer.subscription.updated",
        "customer.subscription.deleted",
        "customer.subscription.paused",
        "customer.subscription.resumed",
    ]
    .into_iter()
    .enumerate()
    {
        let event = verified(
            &format!("evt_kind_{index}"),
            kind,
            NOW - index as i64,
            subscription("sub_current", "active", NOW - 1000),
        );
        assert!(event.recognized());
        assert_eq!(event.event_created(), Some(NOW - index as i64));
    }

    let event = verified(
        "evt_unknown",
        "invoice.paid",
        NOW,
        json!({"malformed": true}),
    );
    assert!(!event.recognized());
    let latest = parse(&subscription("sub_current", "active", NOW - 1000));
    assert!(
        decide_lifecycle(&event, &latest, CurrentState::NoLocalSubscription)
            .unwrap()
            .is_none()
    );
}

#[test]
fn lifecycle_rejects_bad_signature_identity_time_and_owned_data() {
    let object = subscription("sub_current", "active", NOW - 1000);
    let raw = event(
        "evt_verified",
        "customer.subscription.updated",
        NOW,
        object.clone(),
    );
    assert!(matches!(
        verify_lifecycle_event(&raw, "forged", &[SECRET], NOW, VERSION, EXPECTED),
        Err(Error::InvalidEvent)
    ));

    for (id, created) in [("not_an_event", NOW), ("evt_missing_time", -1)] {
        let raw = event(id, "customer.subscription.updated", created, object.clone());
        assert!(
            verify_lifecycle_event(&raw, &sign(&raw), &[SECRET], NOW, VERSION, EXPECTED).is_err()
        );
    }

    let mut missing_user = object;
    missing_user["metadata"] = json!({});
    let raw = event(
        "evt_missing_user",
        "customer.subscription.updated",
        NOW,
        missing_user,
    );
    assert!(verify_lifecycle_event(&raw, &sign(&raw), &[SECRET], NOW, VERSION, EXPECTED).is_err());
}

#[test]
fn an_event_signed_for_the_old_basil_version_is_refused() {
    // The endpoint moved from basil to dahlia. A basil event, even correctly signed, must
    // not be read with the dahlia schema.
    let raw = String::from_utf8(event(
        "evt_old_version",
        "customer.subscription.updated",
        NOW,
        subscription("sub_current", "active", NOW - 1000),
    ))
    .unwrap()
    .replace("2026-08-26.dahlia", "2025-03-31.basil")
    .into_bytes();
    assert!(matches!(
        verify_lifecycle_event(&raw, &sign(&raw), &[SECRET], NOW, VERSION, EXPECTED),
        Err(Error::InvalidEvent)
    ));
}

#[test]
fn lifecycle_uses_current_provider_state_not_event_time() {
    let snapshot = subscription("sub_current", "past_due", NOW - 1000);
    let event = verified(
        "evt_delayed",
        "customer.subscription.updated",
        NOW - 200,
        snapshot,
    );
    let latest = parse(&subscription("sub_current", "active", NOW - 1000));
    let decision = decide_lifecycle(&event, &latest, CurrentState::NoLocalSubscription)
        .unwrap()
        .unwrap();
    assert!(matches!(
        decision.effect,
        LifecycleEffect::Apply(SubscriptionFact {
            status: Status::Active,
            ..
        })
    ));
    assert_eq!(decision.receipt.event_created, NOW - 200);
}

#[test]
fn replacement_rules_preserve_current_and_allow_equal_nonterminal_restore() {
    let incoming_event = verified(
        "evt_replacement",
        "customer.subscription.created",
        NOW,
        subscription("sub_new", "active", NOW - 100),
    );
    let incoming = parse(&subscription("sub_new", "active", NOW - 100));

    let current = parse(&subscription("sub_current", "past_due", NOW - 200));
    assert!(matches!(
        decide_lifecycle(
            &incoming_event,
            &incoming,
            CurrentState::Replacement { current: &current }
        )
        .unwrap()
        .unwrap()
        .effect,
        LifecycleEffect::RecordOnly(LifecycleReason::CurrentNonterminalWins)
    ));

    let old_terminal = parse(&subscription("sub_current", "canceled", NOW - 100));
    assert!(matches!(
        decide_lifecycle(
            &incoming_event,
            &incoming,
            CurrentState::Replacement {
                current: &old_terminal
            }
        )
        .unwrap()
        .unwrap()
        .effect,
        LifecycleEffect::Apply(_)
    ));

    let terminal_event = verified(
        "evt_terminal_replacement",
        "customer.subscription.deleted",
        NOW,
        subscription("sub_terminal", "canceled", NOW - 100),
    );
    let terminal = parse(&subscription("sub_terminal", "canceled", NOW - 100));
    assert!(matches!(
        decide_lifecycle(
            &terminal_event,
            &terminal,
            CurrentState::Replacement {
                current: &old_terminal
            }
        )
        .unwrap()
        .unwrap()
        .effect,
        LifecycleEffect::RecordOnly(LifecycleReason::EqualCreatedTerminalReplacement)
    ));

    let older = parse(&subscription("sub_new", "active", NOW - 101));
    assert!(matches!(
        decide_lifecycle(
            &incoming_event,
            &older,
            CurrentState::Replacement {
                current: &old_terminal
            }
        )
        .unwrap()
        .unwrap()
        .effect,
        LifecycleEffect::RecordOnly(LifecycleReason::OlderReplacement)
    ));
}

#[test]
fn all_retained_statuses_and_scheduled_cancellation_are_lifecycle_facts() {
    for status in [
        "active",
        "trialing",
        "past_due",
        "unpaid",
        "incomplete",
        "incomplete_expired",
        "paused",
        "canceled",
    ] {
        let mut value = subscription("sub_status", status, NOW - 1000);
        if status == "active" {
            value["cancel_at_period_end"] = json!(true);
        }
        let fact = parse(&value);
        assert_eq!(fact.status.as_str(), status);
        if status == "active" {
            assert!(fact.cancel_at_period_end);
        }
    }
}
