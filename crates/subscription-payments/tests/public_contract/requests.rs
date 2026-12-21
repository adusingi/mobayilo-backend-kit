//! Request building, beta bypass and the complete-history rule.

use super::*;

#[test]
fn dahlia_requests_are_explicit_and_configuration_stays_in_inputs() {
    let customer = customer_request(CustomerRequest {
        user_id: "user_42",
        email: "creator@example.com",
        ownership: OWNER,
        attempt: 1,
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
        origin: ORIGIN,
        return_path: "/billing",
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
            ownership: OWNER,
            attempt: 1,
        },
    )
    .unwrap();
    assert_eq!(action, CustomerAction::BetaBypass);
    let history = history(vec![]);
    assert_eq!(
        plan_checkout(CheckoutPlan {
            beta_access: true,
            local: &[],
            trial_used_by_user: false,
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
fn checkout_requires_complete_history_and_recovers_every_nonterminal_status() {
    assert!(matches!(
        CompleteHistory::after_last_page("cus_user", vec![], 0, false),
        Err(Error::IncompleteHistory)
    ));
    assert!(matches!(
        CompleteHistory::after_last_page("cus_user", vec![], 1, true),
        Err(Error::IncompleteHistory)
    ));
    assert!(matches!(
        plan_checkout(CheckoutPlan {
            beta_access: false,
            local: &[],
            trial_used_by_user: false,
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
        let history = history(vec![fact.clone()]);
        assert!(matches!(
            plan_checkout(CheckoutPlan {
                beta_access: false,
                local: &[],
        trial_used_by_user: false,
                history: Some(&history),
                attempt: None,
                now: NOW,
                new_request: checkout(Some(7), "attempt_recovery"),
                configured_trial_days: Some(7),
            })
            .unwrap(),
            CheckoutAction::Recover { status, .. } if status == fact.status()
        ));
    }
}
