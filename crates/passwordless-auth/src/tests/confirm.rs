//! A1 (review 08): the confirm nonce, the origin check and the cookies.

use super::*;
use crate::sql::{LinkConfirmation, Value, open_confirm, reserve_link};

/// The nonce digest that the link reservation binds (`?7`), if any.
pub(super) fn bound_nonce(confirmation: &LinkConfirmation) -> Option<[u8; 32]> {
    let reserve = reserve_link("app-a", "sign-in", confirmation, 1_001).unwrap();
    match reserve.statement().params()[6] {
        Value::Blob(bytes) => Some(bytes.try_into().unwrap()),
        Value::Null => None,
        _ => panic!("?7 is a blob or NULL"),
    }
}

/// The confirm `POST` with this `Cookie` header and form nonce.
pub(super) fn post(id: &str, token: &str, cookie: Option<&str>, nonce: &str) -> LinkConfirmation {
    let body = format!("id={id}&token={token}&principal=user-1&nonce={nonce}");
    LinkConfirmation::from_post("POST", cookie, &body).unwrap()
}

#[test]
fn a1_the_link_reservation_binds_the_nonce_only_when_cookie_and_form_match() {
    let id = "12345678-1234-4234-8234-123456789abc";
    let token = "ab".repeat(32);
    let query = format!("?id={id}&token={token}");
    let page = open_confirm("app-a", "sign-in", "GET", &query, 1_000).unwrap();
    let nonce = page.nonce();
    assert_eq!(nonce.len(), 64);
    assert_eq!((page.identifier(), page.link_token()), (id, token.as_str()));
    let cookie = format!("theme=dark; {CONFIRM_COOKIE_PREFIX}{id}={nonce}");
    let ok = post(id, &token, Some(&cookie), nonce);
    assert_eq!(bound_nonce(&ok), Some(session_digest(nonce)));
    assert_eq!(
        ok.clear_cookie(),
        format!("{CONFIRM_COOKIE_PREFIX}{id}=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax")
    );
    // A cross-site POST has no cookie; a sibling page cannot read the form.
    let other = "d".repeat(64);
    let forged = [
        (None, nonce),
        (Some("theme=dark"), nonce),
        (None, ""),
        (Some(cookie.as_str()), ""),
        (Some(cookie.as_str()), other.as_str()),
    ];
    for (cookie, form) in forged {
        assert_eq!(
            bound_nonce(&post(id, &token, cookie, form)),
            None,
            "{cookie:?}"
        );
    }
    // The page stores the digest of the nonce, never the nonce.
    let statement = page.statement();
    let Value::Blob(stored) = statement.params()[4] else {
        panic!("?5 is the nonce digest");
    };
    assert_eq!(stored, session_digest(nonce));
    let again = open_confirm("app-a", "sign-in", "GET", &query, 1_000).unwrap();
    assert_ne!(again.nonce(), nonce);
    let Value::Blob(lookup) = statement.params()[5] else {
        panic!("?6 is the link lookup");
    };
    assert_eq!(lookup, session_digest(&token));
    assert_eq!(
        page.set_cookie(1_600),
        format!(
            "{CONFIRM_COOKIE_PREFIX}{id}={nonce}; Path=/; Max-Age=600; Secure; HttpOnly; SameSite=Lax"
        )
    );
    // N5 (review 12): the cookie lives as long as its challenge, at most
    // one hour, never a negative time.
    let max_age = |expires_at: i64| {
        let set = page.set_cookie(expires_at);
        let age = set
            .split("Max-Age=")
            .nth(1)
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        age.parse::<i64>().unwrap()
    };
    assert_eq!(max_age(1_000 + 3_600), 3_600);
    assert_eq!(max_age(1_000 + 3_601), 3_600);
    assert_eq!(max_age(1_001), 1);
    assert_eq!(max_age(900), 0);
}

#[test]
fn a_form_is_accepted_only_from_the_same_origin() {
    let own = "https://example.com";
    let allowed = [
        (Some("same-origin"), Some(own)),
        (Some("same-origin"), None),
        (Some("none"), None),
        (None, Some(own)),
    ];
    for (site, origin) in allowed {
        assert!(
            request_is_same_origin(site, origin, own),
            "{site:?} {origin:?}"
        );
    }
    let refused = [
        (Some("cross-site"), Some("https://evil.example")),
        (Some("same-site"), Some("https://a.example.com")),
        (Some("cross-site"), None),
        (Some("same-origin"), Some("https://evil.example")),
        (None, Some("null")),
        (None, Some("https://evil.example")),
        (None, None),
    ];
    for (site, origin) in refused {
        assert!(
            !request_is_same_origin(site, origin, own),
            "{site:?} {origin:?}"
        );
    }
}

#[test]
fn now_in_milliseconds_is_refused() {
    let key = keys(50);
    let policy = ChallengePolicy::default();
    let millis = 1_800_000_000_000;
    assert!(millis >= LATEST_UNIX_SECONDS);
    let issued = issue(&key, policy, "app-a", "user-1", "sign-in", millis);
    assert_eq!(issued.err(), Some(Error::InvalidPolicy));
    assert!(issue(&key, policy, "app-a", "user-1", "sign-in", -1).is_err());
    let pending = [1_u8; 32];
    assert!(crate::sql::reserve_code("app-a", "sign-in", &pending, "123456", millis).is_err());
    let id = "12345678-1234-4234-8234-123456789abc";
    let query = format!("id={id}&token=t");
    assert!(open_confirm("app-a", "sign-in", "GET", &query, millis).is_err());
    let link = post(id, "t", None, "");
    assert!(reserve_link("app-a", "sign-in", &link, millis).is_err());
    assert!(
        crate::sql::prune(millis).is_err(),
        "it would delete live rows"
    );
}

#[test]
fn cookies_carry_the_host_prefix_and_lax() {
    assert!(PENDING_COOKIE.starts_with("__Host-"));
    assert!(CONFIRM_COOKIE_PREFIX.starts_with("__Host-"));
    assert_eq!(
        set_cookie(PENDING_COOKIE, "ab", -5),
        "__Host-sign-in-pending=ab; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax"
    );
    assert!(clear_cookie(PENDING_COOKIE).contains("Max-Age=0"));
}
