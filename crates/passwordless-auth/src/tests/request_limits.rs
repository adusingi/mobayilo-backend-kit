//! N1 and N2 (review 12): the confirm `POST` accepts only what a browser's
//! urlencoded form serializer and `Cookie` header send, and only up to a
//! size limit.

use super::confirm::bound_nonce;
use super::*;
use crate::sql::LinkConfirmation;

const ID: &str = "12345678-1234-4234-8234-123456789abc";

/// The review's crafted body: a cross-site `enctype="text/plain"` form (or
/// a `no-cors` fetch) sends it raw. Passed where the `Cookie` header goes,
/// it would carry the attacker's nonce as a second cookie pair.
fn crafted(nonce: &str, end: &str) -> String {
    format!(
        "id={ID}&token=t&principal=user-1&nonce={nonce}&x=;{CONFIRM_COOKIE_PREFIX}{ID}={nonce};{end}"
    )
}

#[test]
fn n1_a_crafted_text_plain_body_binds_nothing_even_as_the_cookie_header() {
    let nonce = "c".repeat(64);
    for end in ["\r\n", ""] {
        let body = crafted(&nonce, end);
        for header in [None, Some(body.as_str())] {
            let posted = LinkConfirmation::from_post("POST", header, &body);
            assert!(
                posted
                    .as_ref()
                    .map_or(true, |posted| bound_nonce(posted).is_none()),
                "{end:?} {header:?}"
            );
        }
        // The body is not what a urlencoded serializer sends: refused.
        let refused = LinkConfirmation::from_post("POST", None, &body);
        assert_eq!(refused.err(), Some(Error::InvalidRequest), "{end:?}");
    }
}

#[test]
fn n1_a_cookie_header_with_a_control_byte_binds_nothing() {
    let nonce = "c".repeat(64);
    let pair = format!("{CONFIRM_COOKIE_PREFIX}{ID}={nonce}");
    let body = format!("id={ID}&token=t&principal=user%40example.com&nonce={nonce}");
    let honest = LinkConfirmation::from_post("POST", Some(&format!("a=1; {pair}")), &body);
    assert_eq!(bound_nonce(&honest.unwrap()), Some(session_digest(&nonce)));
    for header in [
        format!("a=1\r\n; {pair}"),
        format!("{pair}\n"),
        format!("a=\t1; {pair}"),
    ] {
        let posted = LinkConfirmation::from_post("POST", Some(&header), &body).unwrap();
        assert_eq!(bound_nonce(&posted), None, "{header:?}");
    }
}

#[test]
fn n2_a_body_or_cookie_header_above_its_limit_is_refused() {
    let nonce = "c".repeat(64);
    let pair = format!("{CONFIRM_COOKIE_PREFIX}{ID}={nonce}");
    let body = format!("id={ID}&token=t&principal=user-1&nonce={nonce}");
    let pad = |body: &str, to: usize| format!("{body}&x={}", "a".repeat(to - body.len() - 3));
    let largest = pad(&body, MAX_CONFIRM_FORM_BYTES);
    assert!(LinkConfirmation::from_post("POST", Some(&pair), &largest).is_ok());
    let above = pad(&body, MAX_CONFIRM_FORM_BYTES + 1);
    let refused = LinkConfirmation::from_post("POST", Some(&pair), &above);
    assert_eq!(refused.err(), Some(Error::InvalidRequest));
    let header = |to: usize| format!("{pair}; x={}", "a".repeat(to - pair.len() - 4));
    let largest = header(MAX_COOKIE_HEADER_BYTES);
    assert_eq!(largest.len(), MAX_COOKIE_HEADER_BYTES);
    let posted = LinkConfirmation::from_post("POST", Some(&largest), &body).unwrap();
    assert_eq!(bound_nonce(&posted), Some(session_digest(&nonce)));
    let above = header(MAX_COOKIE_HEADER_BYTES + 1);
    let refused = LinkConfirmation::from_post("POST", Some(&above), &body);
    assert_eq!(refused.err(), Some(Error::InvalidRequest));
}
