//! `forms` has its own copy of the same-origin rule of `passwordless-auth`:
//! a form crate should not need the sign-in crate. This test keeps the two
//! equal for every combination of the header values that matter.

mod support;

use forms::{Refusal, RequestHeaders, check_request};
use support::CONTACT;

const OWN: &str = "https://example.com";

#[test]
fn the_rule_is_the_rule_of_passwordless_auth() {
    let sites = [
        None,
        Some("same-origin"),
        Some("none"),
        Some("same-site"),
        Some("cross-site"),
        Some(""),
        Some("SAME-ORIGIN"),
    ];
    let origins = [
        None,
        Some(OWN),
        Some("null"),
        Some("https://example.com/"),
        Some("http://example.com"),
        Some("https://evil.example"),
        Some("https://EXAMPLE.com"),
        Some(""),
    ];
    let mut compared = 0;
    for site in sites {
        for origin in origins {
            for own in [OWN, "https://other.example"] {
                assert_eq!(
                    forms::request_is_same_origin(site, origin, own),
                    passwordless_auth::request_is_same_origin(site, origin, own),
                    "{site:?} {origin:?} {own}"
                );
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 112);
}

fn headers<'a>(
    site: Option<&'a str>,
    origin: Option<&'a str>,
    length: Option<&'a str>,
) -> RequestHeaders<'a> {
    RequestHeaders {
        sec_fetch_site: site,
        origin,
        content_length: length,
    }
}

#[test]
fn a_cross_site_post_is_refused_before_its_body() {
    let check = |h: RequestHeaders<'_>| check_request(&CONTACT, &h, OWN);
    assert!(check(headers(Some("same-origin"), Some(OWN), Some("100"))).is_ok());
    assert!(check(headers(None, Some(OWN), Some("100"))).is_ok());
    for refused in [
        headers(
            Some("cross-site"),
            Some("https://evil.example"),
            Some("100"),
        ),
        headers(
            Some("same-site"),
            Some("https://sub.example.com"),
            Some("100"),
        ),
        headers(None, Some("null"), Some("100")),
        headers(None, None, Some("100")),
    ] {
        assert!(matches!(check(refused), Err(Refusal::CrossSite)));
    }
}

#[test]
fn the_declared_size_is_checked_before_the_body_is_read() {
    let check = |length| check_request(&CONTACT, &headers(Some("same-origin"), None, length), OWN);
    let limit = CONTACT.max_body_bytes().to_string();
    let above = (CONTACT.max_body_bytes() + 1).to_string();
    assert!(check(Some(limit.as_str())).is_ok());
    assert!(matches!(
        check(Some(above.as_str())),
        Err(Refusal::TooLarge)
    ));
    assert!(
        matches!(check(None), Err(Refusal::TooLarge)),
        "no Content-Length"
    );
    assert!(matches!(check(Some("-1")), Err(Refusal::TooLarge)));
    assert_eq!(Refusal::CrossSite.status(), 403);
    assert_eq!(Refusal::TooLarge.status(), 413);
}
