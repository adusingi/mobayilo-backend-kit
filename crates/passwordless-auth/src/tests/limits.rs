//! The send-limit policy fails closed.

use super::*;

#[test]
fn only_one_written_row_allows_a_send() {
    let limits = SendLimits::default();
    assert_eq!(limits.decide::<()>(Ok(1)), SendDecision::Send);
    assert_eq!(
        limits.decide::<()>(Ok(0)),
        SendDecision::Refuse(SendRefusal::LimitReached)
    );
    assert_eq!(
        limits.decide::<()>(Ok(2)),
        SendDecision::Refuse(SendRefusal::LimiterUnavailable)
    );
}

#[test]
fn a_limiter_error_refuses_the_request() {
    assert_eq!(
        SendLimits::default().decide(Err("database unavailable")),
        SendDecision::Refuse(SendRefusal::LimiterUnavailable)
    );
}

#[test]
fn limits_must_be_positive_and_hourly_below_daily() {
    assert!(SendLimits::new(0, 10, 10, 50, 3).is_err());
    assert!(SendLimits::new(3, 10, 0, 50, 3).is_err());
    assert!(SendLimits::new(11, 10, 10, 50, 3).is_err());
    assert!(SendLimits::new(3, 10, 51, 50, 3).is_err());
    assert!(SendLimits::new(3, 10, 10, 50, 0).is_err());
    let limits = SendLimits::new(1, 1, 2, 3, 4).unwrap();
    assert_eq!(
        (
            limits.address_client_per_hour(),
            limits.address_client_per_day(),
            limits.client_per_hour(),
            limits.client_per_day(),
            limits.clients_per_address_per_day()
        ),
        (1, 1, 2, 3, 4)
    );
}

#[test]
fn limit_subjects_are_keyed_and_separated_by_kind_and_app() {
    let key = keys(30);
    let address = key.limit_subject("app-a", "address", "a@example.com");
    assert_eq!(
        address,
        key.limit_subject("app-a", "address", "a@example.com")
    );
    assert_ne!(
        address,
        key.limit_subject("app-a", "client", "a@example.com")
    );
    assert_ne!(
        address,
        key.limit_subject("app-b", "address", "a@example.com")
    );
    assert_ne!(
        address,
        keys(31).limit_subject("app-a", "address", "a@example.com")
    );
}
