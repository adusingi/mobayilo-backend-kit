//! A1 (review 08): the confirm nonce, the origin check and the cookies.

use super::*;
use crate::sql::{LinkConfirmation, Value, open_confirm, reserve_link};

/// The nonce digest that the link reservation binds (`?7`), if any.
fn bound_nonce(confirmation: &LinkConfirmation<'_>) -> Option<[u8; 32]> {
    let reserve = reserve_link("app-a", "sign-in", confirmation, 1_001).unwrap();
    match reserve.statement().params()[6] {
        Value::Blob(bytes) => Some(bytes.try_into().unwrap()),
        Value::Null => None,
        _ => panic!("?7 is a blob or NULL"),
    }
}

#[test]
fn a1_the_link_reservation_binds_the_nonce_only_when_cookie_and_form_match() {
    let id = "12345678-1234-4234-8234-123456789abc";
    let token = "ab".repeat(32);
    let page = open_confirm("app-a", "sign-in", id, &token, 1_000).unwrap();
    let nonce = page.nonce();
    assert_eq!(nonce.len(), 64);
    let ok = LinkConfirmation::new(id, &token, "user-1", nonce, nonce);
    assert_eq!(bound_nonce(&ok), Some(session_digest(nonce)));
    // A cross-site POST has no cookie; a sibling page cannot read the form.
    let other = "d".repeat(64);
    for (cookie, form) in [("", nonce), ("", ""), (nonce, ""), (nonce, other.as_str())] {
        let forged = LinkConfirmation::new(id, &token, "user-1", cookie, form);
        assert_eq!(bound_nonce(&forged), None, "cookie {cookie:?}");
    }
    // The page stores the digest of the nonce, never the nonce.
    let statement = page.statement();
    let Value::Blob(stored) = statement.params()[4] else {
        panic!("?5 is the nonce digest");
    };
    assert_eq!(stored, session_digest(nonce));
    assert_ne!(
        open_confirm("app-a", "sign-in", id, &token, 1_000)
            .unwrap()
            .nonce(),
        nonce
    );
    let Value::Blob(lookup) = statement.params()[5] else {
        panic!("?6 is the link lookup");
    };
    assert_eq!(lookup, session_digest(&token));
    assert_eq!(
        page.set_cookie(),
        format!("{CONFIRM_COOKIE}={nonce}; Path=/; Max-Age=600; Secure; HttpOnly; SameSite=Lax")
    );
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
    assert!(open_confirm("app-a", "sign-in", "id", "t", millis).is_err());
    let link = LinkConfirmation::new("id", "t", "user-1", "", "");
    assert!(reserve_link("app-a", "sign-in", &link, millis).is_err());
    assert!(
        crate::sql::prune(millis).is_err(),
        "it would delete live rows"
    );
}

#[test]
fn cookies_carry_the_host_prefix_and_lax() {
    assert!(PENDING_COOKIE.starts_with("__Host-"));
    assert!(CONFIRM_COOKIE.starts_with("__Host-"));
    assert_eq!(
        set_cookie(PENDING_COOKIE, "ab", -5),
        "__Host-sign-in-pending=ab; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax"
    );
    assert!(clear_cookie(CONFIRM_COOKIE).contains("Max-Age=0"));
}
