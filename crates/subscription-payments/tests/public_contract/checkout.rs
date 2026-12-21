//! Checkout planning: trials, retries and completed sessions.

use super::*;

#[test]
fn checkout_trial_history_retry_and_session_lifecycle_are_durable() {
    let mut historical_trial_value = subscription("sub_old", "canceled", NOW - 10_000);
    historical_trial_value["trial_start"] = json!(NOW - 9_000);
    historical_trial_value["trial_end"] = json!(NOW - 100);
    let historical_trial = parse(&historical_trial_value);
    let history = super::history(vec![historical_trial]);
    let action = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: &[],
        trial_used_by_user: false,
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

    let empty = super::history(vec![]);
    let first_use = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: &[],
        trial_used_by_user: false,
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
            local: &[],
            trial_used_by_user: false,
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
            local: &[],
            trial_used_by_user: false,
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
            local: &[],
        trial_used_by_user: false,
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
            local: &[],
            trial_used_by_user: false,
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
        local: &[],
        trial_used_by_user: false,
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
    let history = super::history(vec![local.clone()]);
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
        local: &[StoredSubscription::from(&local)],
        trial_used_by_user: false,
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
    let history = super::history(vec![local.clone()]);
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
                local: &[StoredSubscription::from(&local)],
                trial_used_by_user: false,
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
