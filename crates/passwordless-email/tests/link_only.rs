//! The link-only email through the public API: it says that it has only a
//! link, it never speaks of a code, and it escapes like the email with a code.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use passwordless_email::{Branding, LinkOnly, render_link_only};

fn input(url: &str, expires_seconds: u32) -> LinkOnly<'_> {
    LinkOnly {
        brand: Branding {
            name: "Another & <App>",
            accent: "285dde",
        },
        origin: "https://example.test",
        url,
        expires_seconds,
    }
}

#[test]
fn says_it_has_only_a_link_and_never_speaks_of_a_code() {
    let url = "https://example.test/sign-in?token=synthetic&next=%2F";
    let email = render_link_only(input(url, 600)).unwrap();
    for body in [&email.text, &email.html] {
        assert!(body.contains("This email has only a sign-in link."));
        assert!(body.contains("This link works once, and expire"));
        assert!(body.contains("10 minutes of your request"));
        assert!(body.contains("ignore this email"));
        assert!(!body.to_lowercase().contains("code"), "{body}");
        assert!(!body.to_lowercase().contains("enter"), "{body}");
    }
    assert!(email.text.contains(&format!("\n{url}\n")));
    assert!(email.html.contains("data-link-only"));
    assert!(email.html.contains("data-sign-in-button"));
    assert!(email.html.contains("data-sign-in-fallback"));
    assert_eq!(
        email.html.matches("token=synthetic&amp;next=%2F").count(),
        3
    );
    for forbidden in ["<script", "<img", "src=", "http://", "<link", "@import"] {
        assert!(!email.html.contains(forbidden), "{forbidden}");
    }
}

#[test]
fn escapes_the_brand_and_the_link_and_words_the_lifetime() {
    let email = render_link_only(input("https://example.test/login?q='\"<>", 37)).unwrap();
    assert_eq!(email.subject, "Sign in to Another & <App>");
    assert!(email.html.contains("Another &amp; &lt;App&gt;"));
    assert!(!email.html.contains("Another & <App>"));
    assert!(!email.html.contains("'\"<>"));
    assert!(email.text.contains("37 seconds of your request"));
    let email = render_link_only(input("https://example.test/login", 60)).unwrap();
    assert!(email.text.contains("1 minute of your request"));
}
