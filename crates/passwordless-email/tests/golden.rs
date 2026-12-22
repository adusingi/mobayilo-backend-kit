//! Golden files: the exact text and HTML of both sign-in emails. A change
//! of the look or the words shows up here as a diff of a fixture file.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use passwordless_email::{Branding, SignIn, render};

const BRAND: Branding<'static> = Branding {
    name: "Example & <App>",
    accent: "285dde",
};
const ORIGIN: &str = "https://example.com";
const URL: &str = "https://example.com/sign-in/link?id=abc&token=synthetic";

#[test]
fn email_with_a_code_matches_its_fixtures() {
    let email = render(SignIn {
        brand: BRAND,
        origin: ORIGIN,
        url: URL,
        code: "012345",
        expires_seconds: 600,
    })
    .unwrap();
    assert_eq!(email.subject, "Sign in to Example & <App>");
    assert_eq!(email.text, include_str!("fixtures/code.txt"));
    assert_eq!(email.html, include_str!("fixtures/code.html"));
}
