//! Shared synthetic fixtures for the integration tests.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses a subset; a fixture fails loudly on an unexpected error"
)]

use mail_delivery::Message;

pub const TOKEN: &str = "synthetic_send_mail_token_0123456789";
pub const SENDER: &str = "sender@example.com";
pub const RECIPIENT: &str = "reader@example.com";
pub const NAMESPACE: &str = "synthetic-app";

pub fn message() -> Message {
    Message::new(
        "sign-in:opaque-1",
        RECIPIENT,
        "Sign in",
        "Private code 012345",
        Some("<p>Private code 012345</p>".to_owned()),
    )
    .unwrap()
}

pub fn text_only() -> Message {
    Message::new("sign-in:opaque-2", RECIPIENT, "Sign in", "Code 6789", None).unwrap()
}

/// A settings reader over fixed pairs, like `std::env::var(name).ok()`.
pub fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

/// The headers of a prepared request, as owned pairs.
pub fn headers(request: &mail_delivery::PreparedRequest) -> Vec<(String, String)> {
    request
        .headers()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}
