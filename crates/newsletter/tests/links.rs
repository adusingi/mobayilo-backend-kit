//! The confirmation link, the unsubscribe link and the two headers.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use newsletter::{
    ConfirmLink, Error, LIST_UNSUBSCRIBE_POST, NewsletterKeys, UnsubscribeLink, unsubscribe_headers,
};

const PAGE: &str = "https://example.com/newsletter/unsubscribe";

fn keys() -> NewsletterKeys {
    NewsletterKeys::new(&[7; 32]).unwrap()
}

/// The query string of `url`.
fn query(url: &str) -> &str {
    url.split_once('?').unwrap().1
}

#[test]
fn the_master_key_must_be_32_bytes() {
    assert!(matches!(
        NewsletterKeys::new(&[7; 31]),
        Err(Error::InvalidKey)
    ));
    assert!(matches!(
        NewsletterKeys::new(&[7; 33]),
        Err(Error::InvalidKey)
    ));
}

#[test]
fn a_confirm_link_has_exactly_one_token_of_64_lowercase_hex() {
    let token = "ab".repeat(32);
    assert!(ConfirmLink::read(&format!("t={token}")).is_ok());
    assert!(ConfirmLink::read(&format!("?utm_source=x&t={token}&utm_medium=y")).is_ok());
    for bad in [
        String::new(),
        "t=".to_owned(),
        format!("t={}", "AB".repeat(32)),
        format!("t={}", "ab".repeat(31)),
        format!("t={token}0"),
        format!("t={token}&t={token}"),
        format!("T={token}"),
        format!("t%3D{token}"),
    ] {
        assert!(
            matches!(ConfirmLink::read(&bad), Err(Error::InvalidLink)),
            "{bad}"
        );
    }
}

#[test]
fn an_unsubscribe_link_works_for_its_id_and_list_only() {
    let keys = keys();
    let url = keys.unsubscribe_url("news", 42, PAGE).unwrap();
    assert!(
        url.starts_with("https://example.com/newsletter/unsubscribe?t=42."),
        "{url}"
    );
    let link = UnsubscribeLink::read(&keys, "news", query(&url));
    assert!(link.is_ok());
    // Another list, another key: refused.
    assert!(matches!(
        UnsubscribeLink::read(&keys, "offers", query(&url)),
        Err(Error::InvalidLink)
    ));
    let other_key = NewsletterKeys::new(&[8; 32]).unwrap();
    assert!(matches!(
        UnsubscribeLink::read(&other_key, "news", query(&url)),
        Err(Error::InvalidLink)
    ));
    // The signature of 42 with another id: refused.
    let signature = query(&url).split_once('.').unwrap().1;
    for id in ["41", "43", "042", "+42", "-42", "0", "9007199254740992"] {
        let forged = format!("t={id}.{signature}");
        assert!(
            matches!(
                UnsubscribeLink::read(&keys, "news", &forged),
                Err(Error::InvalidLink)
            ),
            "{id}"
        );
    }
    // One changed character of the signature: refused.
    let mut tampered = query(&url).to_owned();
    let last = tampered.pop().unwrap();
    tampered.push(if last == '0' { '1' } else { '0' });
    assert!(matches!(
        UnsubscribeLink::read(&keys, "news", &tampered),
        Err(Error::InvalidLink)
    ));
}

#[test]
fn the_largest_id_works_and_ids_outside_the_range_are_refused() {
    let keys = keys();
    let max = newsletter::sql::MAX_ID;
    let url = keys.unsubscribe_url("news", max, PAGE).unwrap();
    assert!(UnsubscribeLink::read(&keys, "news", query(&url)).is_ok());
    for id in [0, -1, max + 1] {
        assert!(matches!(
            keys.unsubscribe_url("news", id, PAGE),
            Err(Error::InvalidPolicy)
        ));
    }
}

#[test]
fn a_page_url_is_https_without_query_fragment_or_user() {
    let keys = keys();
    for bad in [
        "http://example.com/u",
        "https://example.com/u?x=1",
        "https://example.com/u#x",
        "https://user@example.com/u",
        "https://example.com/u u",
        "javascript:alert(1)",
        "",
    ] {
        assert!(
            matches!(
                keys.unsubscribe_url("news", 1, bad),
                Err(Error::InvalidEmailInput)
            ),
            "{bad}"
        );
    }
    assert!(matches!(
        keys.unsubscribe_url("News", 1, PAGE),
        Err(Error::InvalidList)
    ));
}

#[test]
fn the_headers_follow_rfc_8058() {
    let url = keys().unsubscribe_url("news", 7, PAGE).unwrap();
    let headers = unsubscribe_headers(&url).unwrap();
    assert_eq!(headers.list_unsubscribe, format!("<{url}>"));
    assert_eq!(headers.list_unsubscribe_post, "List-Unsubscribe=One-Click");
    assert_eq!(LIST_UNSUBSCRIBE_POST, "List-Unsubscribe=One-Click");
    for bad in [
        "http://example.com/u",
        "https://example.com/a>b",
        "https://example.com/\r\nX: y",
    ] {
        assert!(
            matches!(unsubscribe_headers(bad), Err(Error::InvalidEmailInput)),
            "{bad:?}"
        );
    }
}
