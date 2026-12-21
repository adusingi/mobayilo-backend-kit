//! Outcome classes for both providers through `PreparedRequest::classify`.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{
    DeliveryOutcome, MAX_RESPONSE_BYTES, MailConfig, MailpitConfig, PreparedRequest, UnknownReason,
    classify_mailpit_response,
};
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN, message};

fn zeptomail() -> PreparedRequest {
    let config = MailConfig::new(TOKEN, SENDER, NAMESPACE).unwrap();
    config.prepare(&message()).unwrap()
}

fn mailpit() -> PreparedRequest {
    let config = MailpitConfig::new("http://localhost:8025", SENDER, NAMESPACE).unwrap();
    config.prepare(&message()).unwrap()
}

fn unknown(reason: UnknownReason) -> DeliveryOutcome {
    DeliveryOutcome::Unknown { reason }
}

fn accepted_id(outcome: &DeliveryOutcome) -> &str {
    match outcome {
        DeliveryOutcome::Accepted {
            provider_request_id,
        } => provider_request_id.as_str(),
        other => panic!("expected Accepted, got {other:?}"),
    }
}

#[test]
fn zeptomail_accepted_rejected_and_unknown() {
    let request = zeptomail();
    let ok = br#"{"data":[{"code":"EM_104","message":"OK"}],"message":"OK","request_id":"req-1"}"#;
    assert_eq!(accepted_id(&request.classify(201, None, ok)), "req-1");
    // A Mailpit success shape is not a ZeptoMail success.
    let mailpit_ok = br#"{"ID":"abc"}"#;
    assert_eq!(
        request.classify(200, None, mailpit_ok),
        unknown(UnknownReason::MalformedSuccess)
    );
    let rejected = format!(r#"{{"error":{{"code":"TM_4001","message":"{TOKEN} {RECIPIENT}"}}}}"#);
    let outcome = request.classify(401, None, rejected.as_bytes());
    assert_eq!(outcome, DeliveryOutcome::Rejected { status: 401 });
    let shown = format!("{outcome:?}");
    assert!(
        !shown.contains(TOKEN) && !shown.contains(RECIPIENT),
        "{shown}"
    );
    assert_eq!(
        request.classify(429, None, b""),
        unknown(UnknownReason::AmbiguousStatus)
    );
    assert_eq!(
        request.classify(502, None, b""),
        unknown(UnknownReason::ProviderUnavailable)
    );
    assert_eq!(
        request.classify(302, None, b""),
        unknown(UnknownReason::UnexpectedStatus)
    );
}

#[test]
fn mailpit_accepted_rejected_and_unknown() {
    let request = mailpit();
    assert_eq!(
        accepted_id(&request.classify(200, None, br#"{"ID":"iAfZVVe2UQfNSG5BAjgYwa"}"#)),
        "iAfZVVe2UQfNSG5BAjgYwa"
    );
    for body in [
        br#"{}"#.as_slice(),
        br#"{"ID":""}"#.as_slice(),
        br#"{"ID":"has space"}"#.as_slice(),
        br#"{"ID":42}"#.as_slice(),
        b"not json".as_slice(),
    ] {
        assert_eq!(
            request.classify(200, None, body),
            unknown(UnknownReason::MalformedSuccess)
        );
    }
    assert_eq!(
        request.classify(400, None, b"invalid To address"),
        DeliveryOutcome::Rejected { status: 400 }
    );
    for status in [408, 409, 429] {
        assert_eq!(
            request.classify(status, None, b""),
            unknown(UnknownReason::AmbiguousStatus)
        );
    }
    assert_eq!(
        request.classify(500, None, b""),
        unknown(UnknownReason::ProviderUnavailable)
    );
    assert_eq!(
        request.classify(101, None, b""),
        unknown(UnknownReason::UnexpectedStatus)
    );
}

#[test]
fn oversized_answers_are_unknown_for_both_providers() {
    let big = vec![b' '; MAX_RESPONSE_BYTES + 1];
    for request in [zeptomail(), mailpit()] {
        assert_eq!(
            request.classify(200, None, &big),
            unknown(UnknownReason::ResponseTooLarge)
        );
        assert_eq!(
            request.classify(200, Some(MAX_RESPONSE_BYTES as u64 + 1), b""),
            unknown(UnknownReason::ResponseTooLarge)
        );
    }
    assert_eq!(
        classify_mailpit_response(200, None, &big),
        unknown(UnknownReason::ResponseTooLarge)
    );
}
