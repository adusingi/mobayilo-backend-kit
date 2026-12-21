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
        success_url: "https://dokomaps.example/billing?checkout=success",
        cancel_url: "https://dokomaps.example/billing?checkout=cancel",
        idempotency_key: key,
    }
}

#[test]
fn dahlia_requests_are_explicit_and_configuration_stays_in_inputs() {
    let customer = customer_request(CustomerRequest {
        user_id: "user_42",
        email: "creator@example.com",
        idempotency_key: "customer_user_42",
    })
    .unwrap();
    assert_eq!(customer.version, VERSION);
    assert_eq!(customer.path, "/v1/customers");
    assert!(customer.body.contains("metadata%5Buser_id%5D=user_42"));

    let request = checkout_request(checkout(Some(7), "checkout_attempt_1")).unwrap();
    assert_eq!(request.version.as_str(), "2026-08-26.dahlia");
    assert!(request.body.contains("mode=subscription"));
    assert!(
        request
            .body
            .contains("line_items%5B0%5D%5Bprice%5D=price_pro")
    );
    assert!(request.body.contains("line_items%5B0%5D%5Bquantity%5D=1"));
    assert!(request.body.contains("currency=usd"));
    assert!(request.body.contains("trial_period_days%5D=7"));
    assert!(!request.body.contains("29"));

    let portal = portal_request(PortalRequest {
        customer_id: "cus_user",
        return_url: "https://dokomaps.example/billing",
    })
    .unwrap();
    assert_eq!(portal.path, "/v1/billing_portal/sessions");
    assert_eq!(portal.version, VERSION);
}

#[test]
fn beta_bypass_never_constructs_a_provider_request() {
    let action = plan_customer(
        true,
        None,
        CustomerRequest {
            user_id: "not valid because bypass is first",
            email: "",
            idempotency_key: "",
        },
    )
    .unwrap();
    assert_eq!(action, CustomerAction::BetaBypass);
    let history = CompleteHistory::after_last_page(vec![], 1, false).unwrap();
    assert_eq!(
        plan_checkout(CheckoutPlan {
            beta_access: true,
            local: None,
            history: Some(&history),
            attempt: None,
            now: NOW,
            new_request: checkout(Some(7), "attempt_beta"),
            configured_trial_days: Some(7),
        })
        .unwrap(),
        CheckoutAction::BetaBypass
    );
}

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
fn checkout_requires_complete_history_and_recovers_every_nonterminal_status() {
    assert!(matches!(
        CompleteHistory::after_last_page(vec![], 0, false),
        Err(Error::IncompleteHistory)
    ));
    assert!(matches!(
        CompleteHistory::after_last_page(vec![], 1, true),
        Err(Error::IncompleteHistory)
    ));
    assert!(matches!(
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: None,
            history: None,
            attempt: None,
            now: NOW,
            new_request: checkout(Some(7), "attempt_incomplete_history"),
            configured_trial_days: Some(7),
        }),
        Err(Error::IncompleteHistory)
    ));

    for status in [
        "active",
        "trialing",
        "past_due",
        "unpaid",
        "incomplete",
        "paused",
    ] {
        let fact = parse(&subscription("sub_history", status, NOW - 1000));
        let history = CompleteHistory::after_last_page(vec![fact.clone()], 1, false).unwrap();
        assert!(matches!(
            plan_checkout(CheckoutPlan {
                beta_access: false,
                local: None,
                history: Some(&history),
                attempt: None,
                now: NOW,
                new_request: checkout(Some(7), "attempt_recovery"),
                configured_trial_days: Some(7),
            })
            .unwrap(),
            CheckoutAction::Recover(item) if item.status == fact.status
        ));
    }
}

#[test]
fn checkout_trial_history_retry_and_session_lifecycle_are_durable() {
    let mut historical_trial_value = subscription("sub_old", "canceled", NOW - 10_000);
    historical_trial_value["trial_start"] = json!(NOW - 9_000);
    historical_trial_value["trial_end"] = json!(NOW - 100);
    let historical_trial = parse(&historical_trial_value);
    let history = CompleteHistory::after_last_page(vec![historical_trial], 1, false).unwrap();
    let action = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: None,
        history: Some(&history),
        attempt: None,
        now: NOW,
        new_request: checkout(Some(7), "attempt_returning"),
        configured_trial_days: Some(7),
    })
    .unwrap();
    let CheckoutAction::PersistAndSend(request) = action else {
        panic!("expected new checkout");
    };
    assert!(!request.body.contains("trial_period_days"));

    let empty = CompleteHistory::after_last_page(vec![], 1, false).unwrap();
    let first_use = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: None,
        history: Some(&empty),
        attempt: None,
        now: NOW,
        new_request: checkout(None, "attempt_first_use"),
        configured_trial_days: Some(7),
    })
    .unwrap();
    let CheckoutAction::PersistAndSend(first_request) = first_use else {
        panic!("expected first checkout");
    };
    assert!(first_request.body.contains("trial_period_days%5D=7"));

    let canonical = checkout_request(checkout(Some(7), "attempt_lost_response")).unwrap();
    let mut attempt = CheckoutAttempt {
        request_id: "attempt_lost_response".into(),
        created_at: NOW - 60,
        canonical_request: canonical.clone(),
        provider_session: None,
    };
    assert_eq!(
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: None,
            history: Some(&empty),
            attempt: Some(&attempt),
            now: NOW,
            new_request: checkout(Some(7), "unused"),
            configured_trial_days: Some(7),
        })
        .unwrap(),
        CheckoutAction::SendSameRequest(canonical)
    );
    attempt.created_at = NOW - OLD_ATTEMPT_RECONCILIATION_SECONDS;
    assert_eq!(
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: None,
            history: Some(&empty),
            attempt: Some(&attempt),
            now: NOW,
            new_request: checkout(Some(7), "unused"),
            configured_trial_days: Some(7),
        })
        .unwrap(),
        CheckoutAction::ReconcileOldAttempt
    );

    attempt.provider_session = Some(CheckoutSessionFact {
        session_id: "cs_attempt".into(),
        status: SessionStatus::Open,
        url: Some("https://checkout.stripe.example/session".into()),
        subscription_id: None,
    });
    assert!(matches!(
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: None,
            history: Some(&empty),
            attempt: Some(&attempt),
            now: NOW,
            new_request: checkout(Some(7), "unused"),
            configured_trial_days: Some(7),
        })
        .unwrap(),
        CheckoutAction::ReuseOpen { session_id, url }
            if session_id == "cs_attempt" && url.contains("checkout.stripe.example")
    ));

    attempt.provider_session = Some(CheckoutSessionFact {
        session_id: "cs_attempt".into(),
        status: SessionStatus::Complete,
        url: None,
        subscription_id: Some("sub_pending_confirmation".into()),
    });
    assert_eq!(
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: None,
            history: Some(&empty),
            attempt: Some(&attempt),
            now: NOW,
            new_request: checkout(Some(7), "replacement_blocked"),
            configured_trial_days: Some(7),
        })
        .unwrap(),
        CheckoutAction::AwaitConfirmation
    );

    attempt.provider_session.as_mut().unwrap().status = SessionStatus::Expired;
    let replacement = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: None,
        history: Some(&empty),
        attempt: Some(&attempt),
        now: NOW,
        new_request: checkout(Some(7), "replacement_confirmed"),
        configured_trial_days: Some(7),
    })
    .unwrap();
    assert!(matches!(replacement, CheckoutAction::PersistAndSend(_)));
}

#[test]
fn matching_terminal_completed_checkout_can_be_replaced_without_another_trial() {
    let mut local_value = subscription("sub_previous", "canceled", NOW - 10_000);
    local_value["trial_start"] = json!(NOW - 9_000);
    local_value["trial_end"] = json!(NOW - 100);
    let local = parse(&local_value);
    let history = CompleteHistory::after_last_page(vec![local.clone()], 1, false).unwrap();
    let canonical = checkout_request(checkout(None, "attempt_previous")).unwrap();
    let attempt = CheckoutAttempt {
        request_id: "attempt_previous".into(),
        created_at: NOW - 60,
        canonical_request: canonical,
        provider_session: Some(CheckoutSessionFact {
            session_id: "cs_previous".into(),
            status: SessionStatus::Complete,
            url: None,
            subscription_id: Some("sub_previous".into()),
        }),
    };

    let action = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: Some(&local),
        history: Some(&history),
        attempt: Some(&attempt),
        now: NOW,
        new_request: checkout(Some(7), "attempt_returning_after_completion"),
        configured_trial_days: Some(7),
    })
    .unwrap();

    let CheckoutAction::PersistAndSend(request) = action else {
        panic!("matching completed terminal subscription should permit replacement");
    };
    assert!(!request.body.contains("trial_period_days"));
}

#[test]
fn unconfirmed_or_different_completed_checkout_awaits_confirmation() {
    let local = parse(&subscription("sub_previous", "canceled", NOW - 10_000));
    let history = CompleteHistory::after_last_page(vec![local.clone()], 1, false).unwrap();
    let canonical = checkout_request(checkout(None, "attempt_replacement")).unwrap();
    let mut attempt = CheckoutAttempt {
        request_id: "attempt_replacement".into(),
        created_at: NOW - 60,
        canonical_request: canonical,
        provider_session: Some(CheckoutSessionFact {
            session_id: "cs_replacement".into(),
            status: SessionStatus::Complete,
            url: None,
            subscription_id: None,
        }),
    };

    for subscription_id in [None, Some("sub_replacement".into())] {
        attempt.provider_session.as_mut().unwrap().subscription_id = subscription_id;
        assert_eq!(
            plan_checkout(CheckoutPlan {
                beta_access: false,
                local: Some(&local),
                history: Some(&history),
                attempt: Some(&attempt),
                now: NOW,
                new_request: checkout(Some(7), "replacement_blocked"),
                configured_trial_days: Some(7),
            })
            .unwrap(),
            CheckoutAction::AwaitConfirmation
        );
    }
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
