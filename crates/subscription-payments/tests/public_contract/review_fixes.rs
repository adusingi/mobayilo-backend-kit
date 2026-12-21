//! Findings H2, M3, L3–L6, N4 and N5 of the payments security review.

use super::*;

#[test]
fn h2_foreign_or_changed_price_events_are_not_hard_errors() {
    // Another application's subscription on the shared account: ignored
    // before anything is looked up.
    let mut foreign = subscription("sub_foreign", "active", NOW - 10);
    foreign["customer"] = json!("cus_other");
    foreign["metadata"]["application_owner"] = json!("another_app");
    let raw = event("evt_foreign", "customer.subscription.updated", NOW, foreign);
    assert!(matches!(
        verify(&raw).unwrap(),
        SubscriptionEvent::Ignored(Ignored::NotOwned)
    ));
    // Ours, but a customer this host has no row for: the host answers
    // `UnknownCustomer` (2xx) without a fetch; a row of another customer
    // cannot stand in for it.
    let value = subscription("sub_current", "active", NOW - 10);
    let event = verified("evt_x", "customer.subscription.updated", NOW, value.clone());
    let query = sql::select_customer("cus_other", "sub_current").unwrap();
    assert_eq!(
        query.binding(|name| row("sub_current", name)),
        Err(Error::InvalidInput)
    );
    // A plan switch to a price the host does not sell: ignored, but a
    // cancellation on that price is still applied.
    let mut moved = value.clone();
    moved["items"]["data"][0]["price"]["id"] = json!("price_pro_v2");
    assert_eq!(
        decide(&event, &moved),
        LifecycleOutcome::Ignore(LifecycleIgnore::UnknownPrice)
    );
    moved["status"] = json!("canceled");
    assert_eq!(
        applied_status(&decide(&event, &moved)).as_deref(),
        Some("canceled")
    );
    // The user of the fresh state differs from the host's row: review.
    let mut other_user = value;
    other_user["metadata"]["user_id"] = json!("user_other");
    assert_eq!(
        decide(&event, &other_user),
        LifecycleOutcome::Review(Mismatch::User)
    );
}

#[test]
fn m3_only_a_lookup_of_the_same_subscription_is_a_fresh_state() {
    let value = subscription("sub_current", "active", NOW - 10);
    let event = verified(
        "evt_m3",
        "customer.subscription.deleted",
        NOW,
        value.clone(),
    );
    // The answer must be for the subscription the request named.
    let request = pending("sub_other");
    let raw = serde_json::to_vec(&value).unwrap();
    assert!(matches!(
        parse_subscription_from_own_stripe_call(200, &raw, &request, OWNER),
        Err(Error::InvalidProviderFact)
    ));
    // A fresh state of another subscription cannot decide this event.
    let other = fetch(&subscription("sub_other", "active", NOW - 10)).unwrap();
    assert!(matches!(
        decide_lifecycle(&event, &other, PRICES, NOW),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn l3_return_urls_stay_on_the_configured_origin() {
    for path in ["//evil.example/", "https://evil.example", "/a#b", "/a b"] {
        let portal = portal_request(PortalRequest {
            customer_id: "cus_user",
            origin: ORIGIN,
            return_path: path,
        });
        assert!(portal.is_err(), "{path}");
        let mut request = checkout(None, "attempt_1");
        request.success_path = path;
        assert!(checkout_request(request).is_err(), "{path}");
    }
    let request = checkout_request(checkout(None, "attempt_1")).unwrap();
    assert!(
        request
            .body
            .contains("success_url=https%3A%2F%2Fapp.example%2Fbilling")
    );
}

#[test]
fn l4_a_new_attempt_needs_a_new_key_and_keys_name_the_application() {
    let request = checkout_request(checkout(None, "attempt_1")).unwrap();
    assert_eq!(
        request.idempotency_key.as_deref(),
        Some("example_app_checkout_attempt_1")
    );
    assert!(
        request
            .body
            .contains("subscription_data%5Bmetadata%5D%5Bapplication_owner%5D=example_app")
    );
    let attempt = CheckoutAttempt {
        request_id: "attempt_1".into(),
        created_at: NOW - 60,
        canonical_request: request,
        provider_session: Some(CheckoutSessionFact {
            session_id: "cs_1".into(),
            status: SessionStatus::Expired,
            url: None,
            subscription_id: None,
        }),
    };
    let empty = history(vec![]);
    let plan = |attempt_id| {
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: &[],
            trial_used_by_user: false,
            history: Some(&empty),
            attempt: Some(&attempt),
            now: NOW,
            new_request: checkout(None, attempt_id),
            configured_trial_days: None,
        })
    };
    assert!(matches!(plan("attempt_1"), Err(Error::InvalidInput)));
    assert!(matches!(
        plan("attempt_2"),
        Ok(CheckoutAction::PersistAndSend(_))
    ));
}

#[test]
fn l5_history_is_bound_to_the_customer_and_the_trial_is_per_user() {
    let mut other = subscription("sub_other", "canceled", NOW - 10);
    other["customer"] = json!("cus_zzz");
    let foreign = parse(&other);
    assert!(matches!(
        CompleteHistory::after_last_page("cus_user", vec![foreign], 1, false),
        Err(Error::InvalidProviderFact)
    ));
    let empty = history(vec![]);
    let action = plan_checkout(CheckoutPlan {
        beta_access: false,
        local: &[],
        trial_used_by_user: true,
        history: Some(&empty),
        attempt: None,
        now: NOW,
        new_request: checkout(Some(7), "attempt_new_customer"),
        configured_trial_days: Some(7),
    })
    .unwrap();
    let CheckoutAction::PersistAndSend(request) = action else {
        panic!("a new checkout");
    };
    assert!(!request.body.contains("trial_period_days"));
}

#[test]
fn l6_n4_a_second_subscription_keeps_access_when_the_first_ends() {
    let row = |id: &str, status: Status, end: i64| StoredSubscription {
        subscription_id: id.into(),
        customer_id: "cus_user".into(),
        price_id: "price_pro".into(),
        status,
        current_period_end: end,
        trial_used: false,
        unsettled: false,
        held: false,
        past_due_since: None,
        written_at: NOW,
    };
    let both = [
        row("sub_first", Status::Active, NOW + 100),
        row("sub_second", Status::Active, NOW + 100),
    ];
    assert_eq!(
        access(&both, NOW, 0, PastDuePolicy::default()),
        Access::Granted
    );
    assert_eq!(duplicates(&both), ["sub_second"]);
    let first_canceled = [
        row("sub_first", Status::Canceled, NOW + 100),
        row("sub_second", Status::Active, NOW + 100),
    ];
    assert_eq!(
        access(&first_canceled, NOW, 0, PastDuePolicy::default()),
        Access::Granted
    );
    assert!(duplicates(&first_canceled).is_empty());
    let lapsed = [row("sub_first", Status::Active, NOW - 100)];
    assert_eq!(
        access(&lapsed, NOW, 0, PastDuePolicy::default()),
        Access::RefreshFirst
    );
    assert_eq!(
        access(&lapsed, NOW, 3600, PastDuePolicy::default()),
        Access::Granted
    );
    assert_eq!(
        access(
            &[row("sub_first", Status::Unpaid, NOW + 100)],
            NOW,
            0,
            PastDuePolicy::default()
        ),
        Access::Denied
    );
    // Owner decision (ticket 11): past_due grants only inside its window.
    assert!(!Status::PastDue.grants_access() && !Status::Paused.grants_access());
}

#[test]
fn n5_errors_say_whether_stripe_should_retry() {
    use stripe_protocol::Answer;
    assert_eq!(Error::Signature.answer(), Answer::Reject);
    assert_eq!(Error::Unsupported.answer(), Answer::Accept);
    assert_eq!(Error::InvalidProviderFact.answer(), Answer::Retry);
    let mut two_items = subscription("sub_current", "active", NOW - 10);
    two_items["items"]["data"][0]["quantity"] = json!(2);
    assert!(matches!(fetch(&two_items), Err(Error::Unsupported)));
}
