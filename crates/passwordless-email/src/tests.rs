//! Unit tests for rendering and input validation.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use super::*;

fn input(url: &str) -> SignIn<'_> {
    SignIn {
        brand: Branding {
            name: "Another & <App>",
            accent: "285dde",
        },
        origin: "https://example.test",
        url,
        code: "012345",
        expires_seconds: 600,
    }
}

#[test]
fn equivalent_content_and_escaped_html_with_leading_zero_code() {
    let url = "https://example.test/sign-in?token=synthetic&next=%2F";
    let email = render(input(url)).unwrap();
    assert_eq!(email.subject, "Sign in to Another & <App>");
    assert!(email.text.contains("\n012345\n"));
    assert!(email.text.contains(&format!("\n{url}\n")));
    assert!(email.text.contains("10 minutes of your request"));
    assert!(email.text.contains("ignore this email"));
    assert!(email.html.contains(">012345</p>"));
    assert!(email.html.contains("10 minutes of your request"));
    assert!(email.html.contains("ignore this email"));
    assert!(email.html.contains("Another &amp; &lt;App&gt;"));
    assert!(!email.html.contains("Another & <App>"));
    // Button href, fallback href and fallback text.
    assert_eq!(
        email.html.matches("token=synthetic&amp;next=%2F").count(),
        3
    );
    assert!(email.html.contains("overflow-wrap:anywhere"));
    assert!(email.html.contains("data-sign-in-button"));
    assert!(email.html.contains("data-sign-in-fallback"));
    assert!(email.html.contains("#285dde"));
    for forbidden in ["<script", "<img", "src=", "http://", "<link", "@import"] {
        assert!(!email.html.contains(forbidden), "{forbidden}");
    }
}

#[test]
fn rejects_unsafe_or_unbounded_inputs_without_echoing_them() {
    for url in [
        "",
        "javascript:alert(1)",
        "data:text/html,x",
        "http://example.test/login",
        "https://evil.test/login",
        "https://example.test:444/login",
        "https://x@example.test/login",
        "https://x:y@example.test/login",
        "https://example.test/a#secret",
        "https://example.test/\nsecret",
        "https://example.test/ secret",
        "https://example.test\\@evil.test/x",
    ] {
        assert!(render(input(url)).is_err(), "{url}");
    }
    let long = format!("https://example.test/{}", "a".repeat(MAX_URL_BYTES));
    assert!(render(input(&long)).is_err());
    for origin in [
        "http://example.test",
        "https://example.test/path",
        "https://example.test/?q=1",
    ] {
        let mut value = input("https://example.test/login");
        value.origin = origin;
        assert!(render(value).is_err(), "{origin}");
    }
    for name in ["", "   ", "bad\r\nSubject: injected", &"n".repeat(81)] {
        let mut value = input("https://example.test/login");
        value.brand.name = name;
        assert!(render(value).is_err());
    }
    for code in ["12<456", "12345", "1234567", "١٢٣٤٥٦", " 12345"] {
        let mut value = input("https://example.test/login");
        value.code = code;
        assert!(render(value).is_err(), "{code}");
    }
    for accent in ["red;\"x", "#28dde", "28dde", "285ddeff", "zzzzzz"] {
        let mut value = input("https://example.test/login");
        value.brand.accent = accent;
        assert!(render(value).is_err(), "{accent}");
    }
    for seconds in [0, MAX_EXPIRES_SECONDS + 1] {
        let mut value = input("https://example.test/login");
        value.expires_seconds = seconds;
        assert!(render(value).is_err());
    }
    assert_eq!(InvalidInput.to_string(), "invalid passwordless email input");
    assert_eq!(format!("{:?}", InvalidInput), "InvalidInput");
}

#[test]
fn exact_shortened_lifetime_and_attribute_escaping() {
    let mut value = input("https://example.test/login?x=%22%3E%3Cscript%3E&y=ok");
    value.expires_seconds = 37;
    let email = render(value).unwrap();
    assert!(email.text.contains("37 seconds of your request"));
    assert!(!email.html.contains("<script>"));
    assert!(email.html.contains("&amp;y=ok"));
    let mut value = input("https://example.test/login?q='\"<>");
    value.expires_seconds = 60;
    let email = render(value).unwrap();
    assert!(email.text.contains("1 minute of your request"));
    assert!(!email.html.contains("'\"<>"));
}

#[test]
fn unicode_brand_is_text_not_markup() {
    let mut value = input("https://example.test/login");
    value.brand.name = "Café \"Example\"";
    let email = render(value).unwrap();
    assert!(email.text.starts_with("Sign in to Café \"Example\"\n"));
    assert!(email.html.contains("Café &quot;Example&quot;"));
}
