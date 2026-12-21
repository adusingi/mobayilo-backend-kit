//! Unit tests for configuration, request preparation and response classification.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use super::*;

fn config(namespace: &str, sender: &str) -> MailConfig {
    MailConfig::new("synthetic_shared_send_key_0123456789", sender, namespace).unwrap()
}

fn message() -> Message {
    Message::new(
        "verification:opaque-123",
        "reader@example.com",
        "Sign in",
        "Private code 012345",
        Some("<p>Private code 012345</p>".to_owned()),
    )
    .unwrap()
}

#[test]
fn app_namespace_and_sender_are_separate_and_tracking_is_off() {
    let first = config("app-one", "one@example.com")
        .prepare(&message())
        .unwrap();
    let second = config("app-two", "two@example.com")
        .prepare(&message())
        .unwrap();
    let first_body: serde_json::Value = serde_json::from_slice(first.body()).unwrap();
    let second_body: serde_json::Value = serde_json::from_slice(second.body()).unwrap();
    assert_eq!(first.endpoint(), ZEPTOMAIL_ENDPOINT);
    assert_eq!(first_body["from"]["address"], "one@example.com");
    assert_eq!(second_body["from"]["address"], "two@example.com");
    assert_ne!(first.client_reference(), second.client_reference());
    assert!(!first.client_reference().contains("reader"));
    assert!(!first.client_reference().contains("012345"));
    assert_eq!(first_body["track_opens"], false);
    assert_eq!(first_body["track_clicks"], false);
}

#[test]
fn invalid_input_is_bounded_and_does_not_echo_private_values() {
    let private = "private-recipient@EXAMPLE.COM";
    let error = match Message::new("opaque", private, "Subject", "body", None) {
        Ok(_) => panic!("non-canonical recipient must be rejected"),
        Err(error) => error,
    };
    assert_eq!(error, InvalidInput::Recipient);
    assert!(!error.to_string().contains(private));
    assert!(!format!("{error:?}").contains(private));
    assert_eq!(error.to_string(), "invalid mail delivery input");

    assert!(MailConfig::new("short", "one@example.com", "app-one").is_err());
    assert!(Message::new("opaque", "a@example.invalid", "Subject", "body", None).is_err());
    assert!(Message::new("opaque", "a@example.com", "bad\r\nsubject", "body", None).is_err());
}

#[test]
fn response_classification_requires_bounded_documented_success() {
    let accepted =
        br#"{"data":[{"code":"EM_104","message":"OK"}],"message":"OK","request_id":"req-owned-1"}"#;
    assert_eq!(
        classify_response(200, Some(accepted.len() as u64), accepted),
        DeliveryOutcome::Accepted {
            provider_request_id: ProviderRequestId("req-owned-1".to_owned())
        }
    );
    for body in [
        br#"{}"#.as_slice(),
        br#"{"data":[],"request_id":"req-empty"}"#.as_slice(),
        br#"{"data":[{"code":"EM_999"}],"request_id":"req-wrong"}"#.as_slice(),
        br#"{"data":[{"code":"EM_104"}],"request_id":"contains space"}"#.as_slice(),
    ] {
        assert_eq!(
            classify_response(200, None, body),
            DeliveryOutcome::Unknown {
                reason: UnknownReason::MalformedSuccess
            }
        );
    }
    assert_eq!(
        classify_response(400, None, b"private provider body"),
        DeliveryOutcome::Rejected { status: 400 }
    );
    for status in [408, 409, 429] {
        assert_eq!(
            classify_response(status, None, b"ignored"),
            DeliveryOutcome::Unknown {
                reason: UnknownReason::AmbiguousStatus
            }
        );
    }
    assert_eq!(
        classify_response(503, None, b"ignored"),
        DeliveryOutcome::Unknown {
            reason: UnknownReason::ProviderUnavailable
        }
    );
    assert_eq!(
        classify_response(200, Some((MAX_RESPONSE_BYTES + 1) as u64), b""),
        DeliveryOutcome::Unknown {
            reason: UnknownReason::ResponseTooLarge
        }
    );
}
