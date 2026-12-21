//! F1 (final payments review): only a 2xx subscription object is read as
//! Stripe's state. An error answer is `Err` (retry later), never a hold.

use super::*;

const PRICES: &[&str] = &["price_pro"];
const ERROR_BODY: &[u8] = br#"{"error":{"type":"rate_limit_error","code":"rate_limit"}}"#;

#[test]
fn f1_an_error_status_or_error_body_is_a_retry_never_a_hold() {
    let good = serde_json::to_vec(&subscription("sub_1", "active", NOW - 10)).unwrap();
    let pending = pending("sub_1");
    let answers: [(u16, &[u8]); 6] = [
        (429, ERROR_BODY),
        (500, br#"{"error":{"type":"api_error"}}"#),
        (401, br#"{"error":{"type":"invalid_request_error"}}"#),
        // The status alone decides: a subscription body with 404 or 302.
        (404, &good),
        (302, &good),
        // A 2xx body that is Stripe's error JSON, not a subscription.
        (200, ERROR_BODY),
    ];
    for (status, raw) in answers {
        let refresh = decide_refresh(&pending, status, raw, OWNER, PRICES, NOW);
        assert_eq!(refresh, Err(Error::ProviderAnswer), "{status}");
        assert_eq!(
            Error::ProviderAnswer.answer(),
            stripe_protocol::Answer::Retry
        );
        let parsed = parse_subscription_from_own_stripe_call(status, raw, &pending, OWNER);
        assert_eq!(parsed.err(), Some(Error::ProviderAnswer), "{status}");
    }
    for status in [200, 201, 299] {
        let refresh = decide_refresh(&pending, status, &good, OWNER, PRICES, NOW);
        assert!(matches!(refresh, Ok(RefreshOutcome::Apply(_))), "{status}");
    }
}

#[test]
fn f1_a_2xx_subscription_that_cannot_be_stored_still_holds() {
    let pending = pending("sub_1");
    let odd = serde_json::to_vec(&subscription("sub_1", "suspended", NOW - 10)).unwrap();
    let refresh = decide_refresh(&pending, 200, &odd, OWNER, PRICES, NOW);
    assert!(matches!(
        refresh,
        Ok(RefreshOutcome::Hold(HoldReason::Unreadable, _))
    ));
}
