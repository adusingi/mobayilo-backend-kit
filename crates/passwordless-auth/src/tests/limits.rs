//! The send-limit policy fails closed.

use super::*;

/// A new challenge, decided with `with_code`.
fn decide(with_code: Result<&[i64], &str>) -> SendDecision {
    let new = issue(
        &keys(32),
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    );
    SendLimits::default().decide(new.unwrap(), with_code)
}

fn refusal(decision: SendDecision) -> Option<SendRefusal> {
    match decision {
        SendDecision::Send(_) => None,
        SendDecision::Refuse(refusal) => Some(refusal),
    }
}

#[test]
fn only_one_returned_row_allows_a_send_and_it_says_whether_a_code_goes() {
    let SendDecision::Send(with_code) = decide(Ok(&[1])) else {
        panic!("[1] sends the code and the link");
    };
    assert_eq!(with_code.secrets().code().map(str::len), Some(6));
    assert_eq!(with_code.secrets().link_token().len(), 64);
    // A2: past the code cap the email carries the link only.
    let SendDecision::Send(link_only) = decide(Ok(&[0])) else {
        panic!("[0] sends the link only");
    };
    assert!(link_only.secrets().code().is_none());
    assert_eq!(link_only.secrets().link_token().len(), 64);
    assert_eq!(
        link_only.pending_cookie(),
        format!(
            "{PENDING_COOKIE}={}; Path=/; Max-Age=600; Secure; HttpOnly; SameSite=Lax",
            link_only.pending().token()
        )
    );
    assert_eq!(refusal(decide(Ok(&[]))), Some(SendRefusal::LimitReached));
    for unexpected in [&[1, 1][..], &[2], &[-1]] {
        let decision = decide(Ok(unexpected));
        assert_eq!(refusal(decision), Some(SendRefusal::LimiterUnavailable));
    }
}

#[test]
fn a_limiter_error_refuses_the_request() {
    let decision = decide(Err("database unavailable"));
    assert_eq!(refusal(decision), Some(SendRefusal::LimiterUnavailable));
}

#[test]
fn limits_must_be_positive_and_hourly_below_daily() {
    assert!(SendLimits::new(0, 10, 10, 50, 10, 50).is_err());
    assert!(SendLimits::new(3, 10, 0, 50, 10, 50).is_err());
    assert!(SendLimits::new(11, 10, 10, 50, 10, 50).is_err());
    assert!(SendLimits::new(3, 10, 51, 50, 10, 50).is_err());
    assert!(SendLimits::new(3, 10, 10, 50, 0, 50).is_err());
    assert!(
        SendLimits::new(3, 10, 10, 50, 51, 50).is_err(),
        "code cap above mail cap"
    );
    let limits = SendLimits::new(1, 1, 2, 3, 4, 5).unwrap();
    assert_eq!(
        (
            limits.address_client_per_hour(),
            limits.address_client_per_day(),
            limits.client_per_hour(),
            limits.client_per_day(),
            limits.code_mails_per_day(),
            limits.mails_per_address_per_day()
        ),
        (1, 1, 2, 3, 4, 5)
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
