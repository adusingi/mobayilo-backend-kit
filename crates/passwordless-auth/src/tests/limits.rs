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
    new.unwrap().decide(with_code)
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
    // Review 10 (M1): an unexpected single value degrades to the link only;
    // more than one row means no clear stored challenge, so it refuses.
    for unexpected in [&[2][..], &[-1]] {
        let SendDecision::Send(delivery) = decide(Ok(unexpected)) else {
            panic!("one row: a challenge is stored");
        };
        assert!(delivery.secrets().code().is_none());
    }
    let decision = decide(Ok(&[1, 1]));
    assert_eq!(refusal(decision), Some(SendRefusal::LimiterUnavailable));
}

#[test]
fn m1_the_link_only_policy_acts_in_the_batch_and_decide_follows_its_row() {
    // L2 (review 12): the policy is given once, in the `SendSubject` of the
    // issue batch. With `LinkOnly` the batch binds a code ration of 0, so
    // step 1 returns `[0]`, and `[0]` is a link-only email.
    let new = issue(
        &keys(33),
        ChallengePolicy::default(),
        "app-a",
        "user-1",
        "sign-in",
        1_000,
    )
    .unwrap();
    let digest = [1_u8; 32];
    let link_only = crate::sql::SendSubject {
        limits: SendLimits::default().with_code_policy(CodePolicy::LinkOnly),
        address_digest: &digest,
        client_digest: &digest,
        network_digest: &digest,
    };
    let batch = crate::sql::issue(new.record(), &link_only, None);
    let code_limits: Vec<bool> = [10, 12]
        .into_iter()
        .map(|index| matches!(batch[0].params()[index], crate::sql::Value::Integer(0)))
        .collect();
    assert_eq!(code_limits, [true, true], "?11 and ?13 bind 0");
    drop(batch);
    let SendDecision::Send(delivery) = new.decide::<()>(Ok(&[0])) else {
        panic!("one row is a send");
    };
    assert!(delivery.secrets().code().is_none());
    assert_eq!(delivery.secrets().link_token().len(), 64);
}

#[test]
fn m1_the_defaults_ration_codes_per_address_and_for_the_app() {
    let limits = SendLimits::default();
    assert_eq!(limits.code_mails_per_day(), 3);
    assert_eq!(limits.app_code_mails_per_hour(), 1_000);
    assert_eq!(limits.code_policy(), CodePolicy::Rationed);
    assert!(limits.with_app_code_mails_per_hour(0).is_err());
    let set = limits.with_app_code_mails_per_hour(7).unwrap();
    assert_eq!(set.app_code_mails_per_hour(), 7);
    let new = SendLimits::new(1, 1, 2, 3, 4, 5).unwrap();
    assert_eq!(
        new.app_code_mails_per_hour(),
        DEFAULT_APP_CODE_MAILS_PER_HOUR
    );
}

#[test]
fn m1_the_link_only_policy_binds_no_code_ration() {
    let (record, _, _) = issued(&keys(34));
    let digest = [1_u8; 32];
    let rationed = crate::sql::SendSubject {
        limits: SendLimits::default(),
        address_digest: &digest,
        client_digest: &digest,
        network_digest: &digest,
    };
    let integer =
        |statement: &crate::sql::Statement<'_>, index: usize| match statement.params()[index] {
            crate::sql::Value::Integer(value) => value,
            _ => panic!("?{} is an integer", index + 1),
        };
    let batch = crate::sql::issue(&record, &rationed, None);
    assert_eq!((integer(&batch[0], 10), integer(&batch[0], 12)), (3, 1_000));
    let link_only = crate::sql::SendSubject {
        limits: SendLimits::default().with_code_policy(CodePolicy::LinkOnly),
        ..rationed
    };
    let batch = crate::sql::issue(&record, &link_only, None);
    assert_eq!((integer(&batch[0], 10), integer(&batch[0], 12)), (0, 0));
    assert_eq!(integer(&batch[0], 11), 50, "the mail cap stays");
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
