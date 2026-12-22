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

/// True when both renderers refuse `value`. The link-only renderer gets the
/// same input without its code.
fn both_refuse(value: SignIn<'_>) -> bool {
    let link_only = LinkOnly {
        brand: Branding {
            name: value.brand.name,
            accent: value.brand.accent,
        },
        origin: value.origin,
        url: value.url,
        expires_seconds: value.expires_seconds,
    };
    render_link_only(link_only).is_err() && render(value).is_err()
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
fn both_renderers_reject_unsafe_or_unbounded_inputs() {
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
        assert!(both_refuse(input(url)), "{url}");
    }
    let long = format!("https://example.test/{}", "a".repeat(MAX_URL_BYTES));
    assert!(both_refuse(input(&long)));
    for origin in [
        "http://example.test",
        "https://example.test/path",
        "https://example.test/?q=1",
    ] {
        let mut value = input("https://example.test/login");
        value.origin = origin;
        assert!(both_refuse(value), "{origin}");
    }
    for name in ["", "   ", "bad\r\nSubject: injected", &"n".repeat(81)] {
        let mut value = input("https://example.test/login");
        value.brand.name = name;
        assert!(both_refuse(value));
    }
    for code in ["12<456", "12345", "1234567", "١٢٣٤٥٦", " 12345"] {
        let mut value = input("https://example.test/login");
        value.code = code;
        assert!(render(value).is_err(), "{code}");
    }
    for accent in ["red;\"x", "#28dde", "28dde", "285ddeff", "zzzzzz"] {
        let mut value = input("https://example.test/login");
        value.brand.accent = accent;
        assert!(both_refuse(value), "{accent}");
    }
    for seconds in [0, MAX_EXPIRES_SECONDS + 1] {
        let mut value = input("https://example.test/login");
        value.expires_seconds = seconds;
        assert!(both_refuse(value));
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

#[test]
fn a_brand_with_bidi_zero_width_or_separator_characters_is_refused() {
    let refused = [
        '\u{2028}',
        '\u{2029}',
        '\u{200B}',
        '\u{FEFF}',
        '\u{202A}',
        '\u{202B}',
        '\u{202C}',
        '\u{202D}',
        '\u{202E}',
        '\u{2066}',
        '\u{2067}',
        '\u{2068}',
        '\u{2069}',
        // Review 19c L3.
        '\u{00AD}',
        '\u{061C}',
        '\u{180E}',
        '\u{2060}',
        '\u{2061}',
        '\u{2062}',
        '\u{2063}',
        '\u{2064}',
        // Review 20 L4: blank-looking characters and tags.
        '\u{115F}',
        '\u{1160}',
        '\u{3164}',
        '\u{FFA0}',
        '\u{206A}',
        '\u{206F}',
        '\u{FFF9}',
        '\u{FFFB}',
        '\u{2800}',
        '\u{E0000}',
        '\u{E0067}',
        '\u{E007F}',
    ];
    for c in refused {
        let name = format!("A{c}B");
        let mut value = input("https://example.test/login");
        value.brand.name = &name;
        assert!(both_refuse(value), "U+{:04X}", u32::from(c));
    }
    // Joiners, direction marks and emoji sequences are real text.
    for name in [
        "می\u{200C}خواهم",
        "Acme \u{200E}(EN)",
        "שלום \u{200F}Acme",
        "Team \u{1F469}\u{200D}\u{1F4BB}",
    ] {
        let mut value = input("https://example.test/login");
        value.brand.name = name;
        assert!(render(value).is_ok(), "{name}");
    }
}
