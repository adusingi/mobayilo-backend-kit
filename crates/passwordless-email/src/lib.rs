//! Pure, bounded passwordless email rendering. No account policy or I/O.
//!
//! The caller owns the trusted application origin, challenge issuance, expiry
//! and atomic consumption. Rendering neither creates nor verifies credentials,
//! and the crate has no framework, database, async runtime, filesystem, SMTP,
//! cryptography or network dependency; `url` is its only dependency.
//!
//! Storage boundary (not implemented here): a host application stores only
//! digests of the code and link, and must consume a challenge with a single
//! atomic conditional write that both checks "unclaimed, unexpired, attempts
//! remaining" and marks it claimed, then rotates the session. PostgreSQL may
//! use a row lock; native SQLite and Cloudflare D1 can use one
//! `UPDATE ... WHERE claimed IS NULL AND expires > ? RETURNING ...` statement
//! (or a D1 batch) without an interactive SQL transaction.

#![forbid(unsafe_code)]

use std::fmt;
use url::Url;

/// Longest accepted URL or origin, in bytes.
pub const MAX_URL_BYTES: usize = 2048;
/// Longest accepted brand name, in bytes.
pub const MAX_BRAND_BYTES: usize = 80;
/// Longest accepted challenge lifetime.
pub const MAX_EXPIRES_SECONDS: u32 = 3600;

/// Bearer-containing output: deliberately not Debug.
pub struct Email {
    pub subject: String,
    pub text: String,
    pub html: String,
}

/// Brand display only; the application decides which brand it trusts.
pub struct Branding<'a> {
    pub name: &'a str,
    /// Six hexadecimal digits, without a leading '#'.
    pub accent: &'a str,
}

/// Bearer-containing inputs: deliberately not Debug.
pub struct SignIn<'a> {
    pub brand: Branding<'a>,
    /// Trusted configured origin, never derived from an incoming Host header.
    pub origin: &'a str,
    /// The sign-in link; it must be HTTPS on `origin`.
    pub url: &'a str,
    /// Six ASCII digits; leading zeros are significant.
    pub code: &'a str,
    /// Time from challenge issuance, not a fresh window starting at delivery.
    pub expires_seconds: u32,
}

/// Fixed category only; never includes invalid input or URL parse diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidInput;

impl fmt::Display for InvalidInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid passwordless email input")
    }
}

impl std::error::Error for InvalidInput {}

fn https(value: &str) -> Result<Url, InvalidInput> {
    if value.is_empty()
        || value.len() > MAX_URL_BYTES
        || value.chars().any(|c| c.is_control() || c.is_whitespace())
        || value.contains('\\')
    {
        return Err(InvalidInput);
    }
    let url = Url::parse(value).map_err(|_| InvalidInput)?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(InvalidInput);
    }
    Ok(url)
}

/// Escapes text for HTML element content and double-quoted attributes.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn valid_brand(brand: &Branding<'_>) -> bool {
    !brand.name.trim().is_empty()
        && brand.name.len() <= MAX_BRAND_BYTES
        && !brand.name.chars().any(char::is_control)
        && brand.accent.len() == 6
        && brand.accent.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Validates and renders equivalent text and HTML. Only HTTPS on the caller's
/// configured origin is allowed; raw input is never interpreted as markup.
/// The HTML has no script, image, remote resource or tracking.
pub fn render(input: SignIn<'_>) -> Result<Email, InvalidInput> {
    let origin = https(input.origin)?;
    let url = https(input.url)?;
    if origin.path() != "/"
        || origin.query().is_some()
        || origin.origin() != url.origin()
        || !valid_brand(&input.brand)
        || input.code.len() != 6
        || !input.code.bytes().all(|b| b.is_ascii_digit())
        || !(1..=MAX_EXPIRES_SECONDS).contains(&input.expires_seconds)
    {
        return Err(InvalidInput);
    }
    let subject = format!("Sign in to {}", input.brand.name);
    let expiry = if input.expires_seconds.is_multiple_of(60) {
        let minutes = input.expires_seconds / 60;
        format!("{minutes} minute{}", if minutes == 1 { "" } else { "s" })
    } else {
        format!("{} seconds", input.expires_seconds)
    };
    let lifetime = format!(
        "This link and code work once, and expire within {expiry} of your request. \
         Using either one makes both unusable."
    );
    let intro = "Use the button below to sign in. No password needed. The link opens a \
                 confirmation page; confirm there to finish signing in.";
    let ignore = "If you did not ask to sign in, you can ignore this email.";
    let fallback = "If the button does not work, copy this link into your browser:";
    let (code, link) = (input.code, url.as_str());
    let text = format!(
        "{subject}\n\n{intro}\n\nOr enter this verification code:\n{code}\n\n\
         {fallback}\n{link}\n\n{lifetime}\n\n{ignore}\n"
    );
    let title = escape(&subject);
    let code = escape(code);
    let link = escape(link);
    let accent = input.brand.accent;
    let muted = "color:#53657c;line-height:1.6;margin:0 0 12px";
    let wrap = "overflow-wrap:anywhere;word-break:break-all";
    let html = format!(
        "<!doctype html>\n\
         <html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title></head>\n\
         <body style=\"margin:0;padding:16px;background:#eef5fb;color:#142139;\
         font-family:Arial,Helvetica,sans-serif\">\n\
         <main style=\"box-sizing:border-box;max-width:560px;margin:0 auto;\
         padding:28px 20px;background:#ffffff;border:1px solid #e2edf6;border-radius:24px\">\n\
         <h1 style=\"margin:0 0 20px;font-size:26px;line-height:1.2\">{title}</h1>\n\
         <p style=\"margin:0 0 16px;line-height:1.6\">{intro}</p>\n\
         <p style=\"margin:24px 0 28px\"><a data-sign-in-button href=\"{link}\" \
         style=\"display:inline-block;padding:16px 28px;background:#{accent};color:#ffffff;\
         border-radius:999px;font-weight:bold;text-decoration:none\">Sign in</a></p>\n\
         <p style=\"margin:0 0 8px;line-height:1.6\">Or enter this verification code:</p>\n\
         <p data-verification-code style=\"font-size:28px;font-weight:bold;\
         letter-spacing:5px;margin:0 0 24px;font-family:Menlo,Consolas,monospace\">{code}</p>\n\
         <p style=\"{muted}\">{lifetime}</p>\n\
         <p style=\"{muted}\">{ignore}</p>\n\
         <p style=\"{muted}\">{fallback}</p>\n\
         <p style=\"margin:0;line-height:1.6;{wrap}\"><a data-sign-in-fallback href=\"{link}\" \
         style=\"color:#{accent};{wrap}\">{link}</a></p>\n\
         </main></body></html>\n"
    );
    Ok(Email {
        subject,
        text,
        html,
    })
}

#[cfg(test)]
mod tests {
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
        value.brand.name = "Café \"Kazoku\"";
        let email = render(value).unwrap();
        assert!(email.text.starts_with("Sign in to Café \"Kazoku\"\n"));
        assert!(email.html.contains("Café &quot;Kazoku&quot;"));
    }
}
