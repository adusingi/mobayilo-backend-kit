//! Consumer test: the sign-in email of `passwordless-email` fits one provider request.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use mail_delivery::{MailConfig, Message, ZEPTOMAIL_ENDPOINT};
use passwordless_email::{Branding, SignIn, render};

#[test]
fn ordinary_renderer_output_prepares_one_provider_request() {
    let rendered = render(SignIn {
        brand: Branding {
            name: "Synthetic App",
            accent: "285dde",
        },
        origin: "https://consumer.example",
        url: "https://consumer.example/sign-in?token=synthetic",
        code: "012345",
        expires_seconds: 600,
    })
    .expect("synthetic renderer input should be valid");
    let message = Message::new(
        "sign-in:opaque-123",
        "reader@example.com",
        rendered.subject,
        rendered.text,
        Some(rendered.html),
    )
    .expect("renderer output should fit the delivery contract");
    let config = MailConfig::new(
        "synthetic_renderer_send_key_0123456789",
        "sender@example.com",
        "synthetic-renderer-app",
    )
    .expect("synthetic configuration should be valid");

    let request = config.prepare(&message).expect("request should prepare");
    let body: serde_json::Value = serde_json::from_slice(request.body()).unwrap();
    assert_eq!(request.endpoint(), ZEPTOMAIL_ENDPOINT);
    assert_eq!(body["subject"], "Sign in to Synthetic App");
    assert!(body["textbody"].as_str().unwrap().contains("012345"));
    assert!(
        body["htmlbody"]
            .as_str()
            .unwrap()
            .contains("token=synthetic")
    );
    assert_eq!(body["track_opens"], false);
    assert_eq!(body["track_clicks"], false);
}
