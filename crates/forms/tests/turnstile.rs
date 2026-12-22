//! The optional Turnstile check: the Siteverify request and the reading
//! of its answers. Nothing is sent to Cloudflare: the answers are the
//! shapes of Cloudflare's documentation ("Validate the token").

use forms::turnstile::{
    Expected, MAX_TOKEN_CHARS, SITEVERIFY_URL, Turnstile, TurnstileRefusal, read_siteverify,
    siteverify,
};

/// Cloudflare's documented test secret that always passes; used only as a
/// constant, never sent.
const TEST_SECRET_PASSES: &str = "1x0000000000000000000000000000000AA";

const EXPECTED: Expected<'static> = Expected {
    hostname: "example.com",
    action: "contact",
};

fn read(status: u16, json: &str) -> Turnstile {
    read_siteverify(status, json.as_bytes(), &EXPECTED)
}

#[test]
fn the_request_is_the_documented_urlencoded_post() {
    let request = siteverify(TEST_SECRET_PASSES, Some("tok en+/="), Some("203.0.113.7"));
    let Ok(request) = request else {
        panic!("request");
    };
    assert_eq!(
        request.url(),
        "https://challenges.cloudflare.com/turnstile/v0/siteverify"
    );
    assert_eq!(SITEVERIFY_URL, request.url());
    assert_eq!(request.content_type(), "application/x-www-form-urlencoded");
    assert_eq!(
        request.body(),
        format!("secret={TEST_SECRET_PASSES}&response=tok+en%2B%2F%3D&remoteip=203.0.113.7")
    );
    let without_ip = siteverify(TEST_SECRET_PASSES, Some("t"), None).map(|r| r.body().to_owned());
    assert_eq!(
        without_ip.ok().as_deref(),
        Some(format!("secret={TEST_SECRET_PASSES}&response=t").as_str())
    );
}

#[test]
fn a_missing_or_malformed_token_needs_no_request() {
    let refused = |r| Err::<(), _>(Turnstile::Refused(r));
    let no_request = |token: Option<&str>| siteverify(TEST_SECRET_PASSES, token, None).map(|_| ());
    assert_eq!(no_request(None), refused(TurnstileRefusal::Missing));
    assert_eq!(no_request(Some("")), refused(TurnstileRefusal::Missing));
    let long = "a".repeat(MAX_TOKEN_CHARS + 1);
    assert_eq!(
        no_request(Some(&long)),
        refused(TurnstileRefusal::Malformed)
    );
    assert_eq!(
        no_request(Some("a\nb")),
        refused(TurnstileRefusal::Malformed)
    );
    assert!(no_request(Some(&"a".repeat(MAX_TOKEN_CHARS))).is_ok());
    assert_eq!(
        siteverify("", Some("t"), None).map(|_| ()),
        Err(Turnstile::Unclear)
    );
}

#[test]
fn success_needs_the_expected_host_and_action() {
    let ok = r#"{"success":true,"challenge_ts":"2022-02-28T15:14:30.096Z","hostname":"example.com","error-codes":[],"action":"contact","cdata":""}"#;
    assert_eq!(read(200, ok), Turnstile::Passed);
    let other_host = ok.replace("\"example.com\"", "\"evil.example\"");
    assert_eq!(
        read(200, &other_host),
        Turnstile::Refused(TurnstileRefusal::Hostname)
    );
    let other_action = ok.replace("\"contact\"", "\"login\"");
    assert_eq!(
        read(200, &other_action),
        Turnstile::Refused(TurnstileRefusal::Action)
    );
    let no_action = r#"{"success":true,"hostname":"example.com"}"#;
    assert_eq!(
        read(200, no_action),
        Turnstile::Refused(TurnstileRefusal::Action)
    );
    assert_eq!(
        read(500, ok),
        Turnstile::Unclear,
        "success with an error status"
    );
}

#[test]
fn token_failures_are_refusals_and_the_rest_is_unclear() {
    let failed = |codes: &str| {
        read(
            200,
            &format!(r#"{{"success":false,"error-codes":[{codes}]}}"#),
        )
    };
    assert_eq!(
        failed(r#""invalid-input-response""#),
        Turnstile::Refused(TurnstileRefusal::Invalid)
    );
    assert_eq!(
        failed(r#""missing-input-response""#),
        Turnstile::Refused(TurnstileRefusal::Invalid)
    );
    assert_eq!(
        failed(r#""timeout-or-duplicate""#),
        Turnstile::Refused(TurnstileRefusal::Spent)
    );
    for unclear in [
        r#""internal-error""#,
        r#""invalid-input-secret""#,
        r#""missing-input-secret""#,
        r#""bad-request""#,
        r#""invalid-input-response","internal-error""#,
        r#""something-new""#,
        "",
    ] {
        assert_eq!(failed(unclear), Turnstile::Unclear, "{unclear}");
    }
    assert_eq!(read(200, "not json"), Turnstile::Unclear);
    assert_eq!(read(502, ""), Turnstile::Unclear);
    let huge = format!(
        r#"{{"success":true,"hostname":"example.com","action":"contact","x":"{}"}}"#,
        "a".repeat(20_000)
    );
    assert_eq!(read(200, &huge), Turnstile::Unclear, "too large to read");
}
