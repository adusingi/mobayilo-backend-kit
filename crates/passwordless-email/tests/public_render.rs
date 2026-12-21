//! Consumer test: renders a sign-in email through the public API only.

#![allow(
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use passwordless_email::{Branding, Email, SignIn, render};

struct PendingDelivery {
    recipient: &'static str,
    message: Email,
}

#[test]
fn consumer_renders_a_synthetic_sign_in_message() {
    let delivery = PendingDelivery {
        recipient: "reader@example.invalid",
        message: render(SignIn {
            brand: Branding {
                name: "Synthetic App",
                accent: "285dde",
            },
            origin: "https://consumer.example",
            url: "https://consumer.example/sign-in?token=synthetic",
            code: "012345",
            expires_seconds: 600,
        })
        .expect("synthetic input should render"),
    };

    assert_eq!(delivery.recipient, "reader@example.invalid");
    assert_eq!(delivery.message.subject, "Sign in to Synthetic App");
    assert!(delivery.message.text.contains("012345"));
    assert!(delivery.message.html.contains("token=synthetic"));
}
