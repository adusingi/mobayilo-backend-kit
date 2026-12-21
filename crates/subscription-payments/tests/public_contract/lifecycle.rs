//! Parsing, signed lifecycle events and the lifecycle decision.

use super::*;

#[test]
fn dahlia_parser_requires_item_level_period_and_exact_owned_configuration() {
    let value = subscription("sub_current", "active", NOW - 1000);
    let fact = parse(&value);
    assert_eq!(fact.current_period_end(), NOW + 2_592_000);
    assert_eq!(fact.status(), Status::Active);

    let mut old_shape = value.clone();
    old_shape["current_period_end"] = json!(NOW + 2_592_000);
    old_shape["items"]["data"][0]
        .as_object_mut()
        .unwrap()
        .remove("current_period_end");
    assert!(fetch(&old_shape).is_err());
    let mut request = subscription_lookup_request("sub_current").unwrap();
    request.version = SupportedVersion::Checkout2024_06_20;
    assert!(matches!(
        parse_subscription_from_own_stripe_call(
            &serde_json::to_vec(&value).unwrap(),
            &request,
            OWNER
        ),
        Err(Error::InvalidVersion)
    ));

    // The owned configuration is now checked by the decision against the
    // host's own customer row and price list (finding H2), not by the parser.
    let event = verified(
        "evt_configuration",
        "customer.subscription.updated",
        NOW,
        value.clone(),
    );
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
        let outcome = fetch(&wrong)
            .and_then(|fresh| decide_lifecycle(&event, Some(BINDING), &fresh, PRICES, NOW));
        assert!(
            !matches!(outcome, Ok(LifecycleOutcome::Apply(_))),
            "{mutation}: {outcome:?}"
        );
    }
}

#[test]
fn signed_lifecycle_kinds_are_recognized_and_unknown_is_inert() {
    for (index, kind) in SUBSCRIPTION_EVENTS.into_iter().enumerate() {
        let event = verified(
            &format!("evt_kind_{index}"),
            kind,
            NOW - index as i64,
            subscription("sub_current", "active", NOW - 1000),
        );
        assert_eq!(event.event_created(), Some(NOW - index as i64));
        assert_eq!(event.subscription_id(), "sub_current");
        assert_eq!(event.customer_id(), "cus_user");
    }

    let raw = event(
        "evt_unknown",
        "invoice.paid",
        NOW,
        json!({"malformed": true}),
    );
    assert!(matches!(
        verify(&raw).unwrap(),
        SubscriptionEvent::Ignored(Ignored::EventType)
    ));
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
    let forged = verify_subscription_event(&raw, "forged", &[SECRET], NOW, OWNER);
    assert!(matches!(forged, Err(Error::Signature)));

    for (id, created) in [("not_an_event", NOW), ("evt_missing_time", -1)] {
        let raw = event(id, "customer.subscription.updated", created, object.clone());
        assert!(verify(&raw).is_err());
    }

    let mut missing_user = object;
    missing_user["metadata"] = json!({"application_owner": "example_app"});
    assert!(fetch(&missing_user).is_err());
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
    assert!(matches!(verify(&raw), Err(Error::InvalidEvent)));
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
    let outcome = decide(&event, &subscription("sub_current", "active", NOW - 1000));
    assert_eq!(applied_status(&outcome).as_deref(), Some("active"));
    assert_eq!(event.event_created(), Some(NOW - 200));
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
        assert_eq!(fact.status().as_str(), status);
        if status == "active" {
            assert!(fact.cancel_at_period_end());
        }
    }
}
