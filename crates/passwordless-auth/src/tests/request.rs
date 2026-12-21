//! L3 and N5 (review 10): the crate reads the confirm request itself, each
//! step checks its method, and each challenge has its own confirm cookie.

use super::confirm::{bound_nonce, post};
use super::*;
use crate::request::{cookie, fields};
use crate::sql::{LinkConfirmation, open_confirm};

const ID: &str = "12345678-1234-4234-8234-123456789abc";
const OTHER_ID: &str = "87654321-4321-4321-9321-cba987654321";

#[test]
fn l3_a_urlencoded_form_or_a_bare_nonce_as_the_cookie_header_binds_nothing() {
    // The review's misuse: the attacker posts his own id, token, principal
    // and nonce cross-site; a host that hands a urlencoded form where the
    // cookie header goes, or the bare nonce, still binds no nonce. A
    // crafted `text/plain` body is refused (`tests/request_limits.rs`).
    let nonce = "c".repeat(64);
    let body = format!("id={ID}&token=t&principal=user-1&nonce={nonce}");
    for header in [body.as_str(), nonce.as_str(), &format!("nonce={nonce}")] {
        let misuse = LinkConfirmation::from_post("POST", Some(header), &body).unwrap();
        assert_eq!(bound_nonce(&misuse), None, "{header}");
    }
}

#[test]
fn l3_each_step_of_the_confirm_flow_takes_only_its_own_method() {
    let query = format!("id={ID}&token=t");
    let body = format!("{query}&principal=user-1&nonce=n");
    for method in ["POST", "HEAD", "get", "PUT", ""] {
        let opened = open_confirm("app-a", "sign-in", method, &query, 1_000);
        assert_eq!(opened.err(), Some(Error::InvalidRequest), "{method}");
    }
    assert!(open_confirm("app-a", "sign-in", "GET", &query, 1_000).is_ok());
    for method in ["GET", "post", "PUT"] {
        let posted = LinkConfirmation::from_post(method, None, &body);
        assert_eq!(posted.err(), Some(Error::InvalidRequest), "{method}");
    }
    assert!(LinkConfirmation::from_post("POST", None, &body).is_ok());
}

#[test]
fn l3_a_missing_repeated_or_malformed_field_is_refused() {
    let bad_queries = [
        "token=t".to_owned(),
        format!("id={ID}"),
        format!("id={ID}&id={ID}&token=t"),
        "id=..%2F..&token=t".to_owned(),
        format!("id={}&token=t", ID.to_uppercase()),
        format!("id={ID}&token=%zz"),
    ];
    for query in &bad_queries {
        let opened = open_confirm("app-a", "sign-in", "GET", query, 1_000);
        assert_eq!(opened.err(), Some(Error::InvalidRequest), "{query}");
    }
    let bad_bodies = [
        format!("id={ID}&token=t&nonce=n"),
        format!("id={ID}&token=t&principal=a&principal=b&nonce=n"),
        format!("id={ID}&token=t&principal=a%20b&nonce=n"),
        format!("id={ID}&token=t&principal=%FF&nonce=n"),
        format!("id={ID}%3B%20x%3Dy&token=t&principal=a&nonce=n"),
    ];
    for body in &bad_bodies {
        let posted = LinkConfirmation::from_post("POST", None, body);
        assert_eq!(posted.err(), Some(Error::InvalidRequest), "{body}");
    }
}

#[test]
fn l3_form_values_are_percent_decoded_and_cookies_parsed_exactly() {
    let [id, principal] = fields(
        "?x=1&principal=a%2Bb%40example.com&id=ab+c",
        ["id", "principal"],
    )
    .unwrap();
    assert_eq!(
        (id.as_str(), principal.as_str()),
        ("ab c", "a+b@example.com")
    );
    assert_eq!(cookie("a=1; b=2 ;c=3", "b"), Some("2"));
    assert_eq!(cookie("a=1; ab=2", "b"), None);
    assert_eq!(
        cookie("b=1; b=2", "b"),
        None,
        "an ambiguous header binds nothing"
    );
    assert_eq!(cookie("", "b"), None);
    // Review 12, N4: only the exact name matches, never a prefix of it or
    // a name that it is a prefix of.
    let name = format!("{CONFIRM_COOKIE_PREFIX}{ID}");
    for header in [
        format!("{name}x=1"),
        format!("x{name}=1"),
        format!("{name}=1"),
    ] {
        let shorter = &name[..name.len() - 1];
        assert_eq!(cookie(&header, shorter), None, "{header}");
    }
    assert_eq!(cookie("bx=1", "b"), None);
    assert_eq!(cookie("b=1", "bx"), None);
    assert_eq!(cookie(&format!("{name}=1"), &name), Some("1"));
}

#[test]
fn n5_two_open_links_in_one_browser_keep_their_own_confirm_cookie() {
    let query = |id: &str| format!("id={id}&token=t");
    let mine = open_confirm("app-a", "sign-in", "GET", &query(ID), 1_000).unwrap();
    let forced = open_confirm("app-a", "sign-in", "GET", &query(OTHER_ID), 1_000).unwrap();
    let (mine_set, forced_set) = (mine.set_cookie(1_600), forced.set_cookie(1_600));
    let pair = |set: &str| set.split(';').next().unwrap().to_owned();
    let header = format!("{}; {}", pair(&mine_set), pair(&forced_set));
    let posted = post(ID, "t", Some(&header), mine.nonce());
    assert_eq!(bound_nonce(&posted), Some(session_digest(mine.nonce())));
    let posted = post(OTHER_ID, "t", Some(&header), forced.nonce());
    assert_eq!(bound_nonce(&posted), Some(session_digest(forced.nonce())));
    let crossed = post(ID, "t", Some(&header), forced.nonce());
    assert_eq!(
        bound_nonce(&crossed),
        None,
        "one challenge's nonce never binds another"
    );
}
