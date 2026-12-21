//! Tests of the native transport against an owned local TLS peer.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod peer;

use super::*;
use crate::ProviderRequestId;
use peer::{certificates, config, message, peer};
use std::fs;

#[tokio::test]
async fn owned_https_enforces_request_response_timeout_redirect_and_tls_bounds() {
    let (directory, ca, certificate, key) = certificates();
    let root = reqwest::Certificate::from_pem(&fs::read(ca).unwrap()).unwrap();

    const SHARED_MESSAGE_ID: &str = "verification:opaque-native-shared";
    const FIRST_SEND_KEY: &str = "synthetic_native_first_send_key_0123456789";
    const SECOND_SEND_KEY: &str = "synthetic_native_second_send_key_9876543210";
    const FIRST_SENDER: &str = "first-sender@example.com";
    const SECOND_SENDER: &str = "second-sender@example.com";
    const FIRST_RECIPIENT: &str = "first-reader@example.com";
    const SECOND_RECIPIENT: &str = "second-reader@example.com";
    const FIRST_NAMESPACE: &str = "native-first-app";
    const SECOND_NAMESPACE: &str = "native-second-app";

    let first_config = MailConfig::new(FIRST_SEND_KEY, FIRST_SENDER, FIRST_NAMESPACE).unwrap();
    let second_config = MailConfig::new(SECOND_SEND_KEY, SECOND_SENDER, SECOND_NAMESPACE).unwrap();
    let first_message = Message::new(
        SHARED_MESSAGE_ID,
        FIRST_RECIPIENT,
        "Sign in",
        "Private code 012345",
        Some("<p>Private code 012345</p>".to_owned()),
    )
    .unwrap();
    let second_message = Message::new(
        SHARED_MESSAGE_ID,
        SECOND_RECIPIENT,
        "Sign in",
        "Private code 012345",
        Some("<p>Private code 012345</p>".to_owned()),
    )
    .unwrap();
    let first_client_reference = first_config
        .prepare(&first_message)
        .unwrap()
        .client_reference()
        .to_owned();
    let second_client_reference = second_config
        .prepare(&second_message)
        .unwrap()
        .client_reference()
        .to_owned();
    assert_ne!(first_client_reference, second_client_reference);

    let (address, first_success) = peer(&directory.0, &certificate, &key, "success", 0);
    let transport = NativeTransport::for_test_peer(
        first_config,
        address,
        Some(root.clone()),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(
        transport.send(&first_message, Duration::from_secs(2)).await,
        Ok(DeliveryOutcome::Accepted {
            provider_request_id: ProviderRequestId("req-owned-mail-delivery".to_owned())
        })
    );
    let first_observed = first_success.finish();
    assert_eq!(first_observed["tls"], true);
    assert_eq!(first_observed["requests"], 1);
    assert_eq!(first_observed["method"], "POST");
    assert_eq!(first_observed["target"], "/v1.1/email");
    assert_eq!(
        first_observed["authorization"],
        format!("Zoho-enczapikey {FIRST_SEND_KEY}")
    );
    assert_ne!(
        first_observed["authorization"],
        format!("Zoho-enczapikey {SECOND_SEND_KEY}")
    );
    assert_eq!(first_observed["body"]["from"]["address"], FIRST_SENDER);
    assert_ne!(first_observed["body"]["from"]["address"], SECOND_SENDER);
    assert_eq!(
        first_observed["body"]["to"][0]["email_address"]["address"],
        FIRST_RECIPIENT
    );
    assert_ne!(
        first_observed["body"]["to"][0]["email_address"]["address"],
        SECOND_RECIPIENT
    );
    assert_eq!(
        first_observed["body"]["client_reference"],
        first_client_reference
    );
    assert_ne!(
        first_observed["body"]["client_reference"],
        second_client_reference
    );
    assert_eq!(first_observed["body"]["track_opens"], false);
    assert_eq!(first_observed["body"]["track_clicks"], false);

    let (address, second_success) = peer(&directory.0, &certificate, &key, "success", 0);
    let transport = NativeTransport::for_test_peer(
        second_config,
        address,
        Some(root.clone()),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(
        transport
            .send(&second_message, Duration::from_secs(2))
            .await,
        Ok(DeliveryOutcome::Accepted {
            provider_request_id: ProviderRequestId("req-owned-mail-delivery".to_owned())
        })
    );
    let second_observed = second_success.finish();
    assert_eq!(second_observed["tls"], true);
    assert_eq!(second_observed["requests"], 1);
    assert_eq!(second_observed["method"], "POST");
    assert_eq!(second_observed["target"], "/v1.1/email");
    assert_eq!(
        second_observed["authorization"],
        format!("Zoho-enczapikey {SECOND_SEND_KEY}")
    );
    assert_ne!(
        second_observed["authorization"],
        format!("Zoho-enczapikey {FIRST_SEND_KEY}")
    );
    assert_eq!(second_observed["body"]["from"]["address"], SECOND_SENDER);
    assert_ne!(second_observed["body"]["from"]["address"], FIRST_SENDER);
    assert_eq!(
        second_observed["body"]["to"][0]["email_address"]["address"],
        SECOND_RECIPIENT
    );
    assert_ne!(
        second_observed["body"]["to"][0]["email_address"]["address"],
        FIRST_RECIPIENT
    );
    assert_eq!(
        second_observed["body"]["client_reference"],
        second_client_reference
    );
    assert_ne!(
        second_observed["body"]["client_reference"],
        first_client_reference
    );
    assert_eq!(second_observed["body"]["track_opens"], false);
    assert_eq!(second_observed["body"]["track_clicks"], false);

    let (address, malformed) = peer(&directory.0, &certificate, &key, "malformed", 0);
    let transport = NativeTransport::for_test_peer(
        config(),
        address,
        Some(root.clone()),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(
        transport.send(&message(), Duration::from_secs(2)).await,
        Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::MalformedSuccess
        })
    );
    assert_eq!(malformed.finish()["requests"], 1);

    let (address, oversized) = peer(&directory.0, &certificate, &key, "oversized", 0);
    let transport = NativeTransport::for_test_peer(
        config(),
        address,
        Some(root.clone()),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(
        transport.send(&message(), Duration::from_secs(2)).await,
        Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::ResponseTooLarge
        })
    );
    assert_eq!(oversized.finish()["requests"], 1);

    let (address, rejected) = peer(&directory.0, &certificate, &key, "rejected", 0);
    let transport = NativeTransport::for_test_peer(
        config(),
        address,
        Some(root.clone()),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(
        transport.send(&message(), Duration::from_secs(2)).await,
        Ok(DeliveryOutcome::Rejected { status: 400 })
    );
    assert_eq!(rejected.finish()["requests"], 1);

    let (address, redirect) = peer(&directory.0, &certificate, &key, "redirect", 0);
    let transport = NativeTransport::for_test_peer(
        config(),
        address,
        Some(root.clone()),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(
        transport.send(&message(), Duration::from_secs(2)).await,
        Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::UnexpectedStatus
        })
    );
    assert_eq!(redirect.finish()["requests"], 1);

    let (address, slow) = peer(&directory.0, &certificate, &key, "success", 250);
    let transport = NativeTransport::for_test_peer(
        config(),
        address,
        Some(root.clone()),
        Duration::from_millis(100),
    )
    .unwrap();
    assert_eq!(
        transport.send(&message(), Duration::from_millis(100)).await,
        Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::Timeout
        })
    );
    assert_eq!(slow.finish()["requests"], 1);

    let (address, untrusted) = peer(&directory.0, &certificate, &key, "success", 0);
    let transport =
        NativeTransport::for_test_peer(config(), address, None, Duration::from_secs(2)).unwrap();
    assert_eq!(
        transport.send(&message(), Duration::from_secs(2)).await,
        Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::Network
        })
    );
    assert_eq!(untrusted.finish()["requests"], 0);

    let transport = NativeTransport::new(config()).unwrap();
    assert_eq!(
        transport.send(&message(), Duration::ZERO).await,
        Err(InvalidInput::Expired)
    );
}
