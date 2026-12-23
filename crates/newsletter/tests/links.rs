//! The confirmation link, the unsubscribe link and the two headers.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use newsletter::{
    ConfirmLink, Error, LIST_UNSUBSCRIBE_POST, MAX_HEADER_URL_BYTES, MAX_PAGE_URL_BYTES,
    NewsletterKeys, UnsubscribeLink, unsubscribe_headers,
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
fn a_confirm_link_has_exactly_one_token_of_64_hex_digits() {
    let token = "ab".repeat(32);
    assert!(ConfirmLink::read(&format!("t={token}")).is_ok());
    assert!(ConfirmLink::read(&format!("?utm_source=x&t={token}&utm_medium=y")).is_ok());
    for bad in [
        String::new(),
        "t=".to_owned(),
        format!("t={}", "ab".repeat(31)),
        format!("t={token}0"),
        format!("t={token}&t={token}"),
        format!("t={token}&%74={token}"),
        format!("%74={token}&t={token}"),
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

#[test]
fn a_confirm_link_is_read_tolerantly() {
    let token = "ab".repeat(32);
    for good in [
        format!("t={}", token.to_uppercase()),
        format!("t=%61{}", &token[1..]),
        format!("%74={token}"),
        format!("t={token}%20"),
        format!("t=%0A{token}%0D%0A"),
        format!("t= {token}\t"),
        format!("utm_source=x&t={token}&ref=%3Cb%3E"),
    ] {
        // The page writes the token back into the action of its form: the
        // canonical token alone, never another field of the URL.
        assert_eq!(ConfirmLink::read(&good).unwrap().as_hex(), token, "{good}");
    }
}

#[test]
fn an_unsubscribe_link_that_a_mail_service_rewrote_still_works() {
    let keys = keys();
    let url = keys.unsubscribe_url("news", 42, PAGE).unwrap();
    let (id, mac) = query(&url)[2..].split_once('.').unwrap();
    for good in [
        format!("t={id}.{}", mac.to_uppercase()),
        format!("t={id}%2E{mac}"),
        format!("t=%34%32.{mac}"),
        format!("t={id}.%{:X}{}", mac.as_bytes()[0], &mac[1..]),
        format!("%74={id}.{mac}"),
        format!("t={id}.{mac}%20"),
        format!("t={id}.{mac}%0A"),
        format!("t=%20{id}.{mac}"),
        format!("utm=1&t={id}.{mac}&x=%74"),
    ] {
        assert!(
            UnsubscribeLink::read(&keys, "news", &good).is_ok(),
            "{good}"
        );
    }
    for bad in [
        format!("t={id}.{mac}&%74={id}.{mac}"),
        format!("%74={id}.{mac}&t={id}.{mac}"),
        format!("t=%2B{id}.{mac}"),
        format!("t=+{id}.{mac}"),
        format!("t=0{id}.{mac}"),
        format!("t={id}.{mac}%00"),
        format!("t={id}%20.{mac}"),
        format!("t={id}.{}", &mac[..63]),
        format!("t={id}.{mac}0"),
    ] {
        assert!(
            matches!(
                UnsubscribeLink::read(&keys, "news", &bad),
                Err(Error::InvalidLink)
            ),
            "{bad}"
        );
    }
}

#[test]
fn the_longest_unsubscribe_url_fits_in_one_header_line() {
    let keys = keys();
    let origin = "https://example.com/";
    let page = format!("{origin}{}", "a".repeat(MAX_PAGE_URL_BYTES - origin.len()));
    let max = newsletter::sql::MAX_ID;
    let url = keys.unsubscribe_url("news", max, &page).unwrap();
    assert_eq!(url.len(), MAX_HEADER_URL_BYTES);
    let headers = unsubscribe_headers(&url).unwrap();
    let line = format!("List-Unsubscribe: {}", headers.list_unsubscribe);
    assert_eq!(line.len(), 998, "the line limit of RFC 5322, section 2.1.1");
    assert!(UnsubscribeLink::read(&keys, "news", query(&url)).is_ok());
    // One byte more is refused by both functions.
    let longer = format!("{page}a");
    assert!(matches!(
        keys.unsubscribe_url("news", 1, &longer),
        Err(Error::InvalidEmailInput)
    ));
    assert!(matches!(
        unsubscribe_headers(&format!("{url}0")),
        Err(Error::InvalidEmailInput)
    ));
}

#[test]
fn a_page_url_is_measured_after_its_encoding() {
    // Each "é" is 2 bytes typed and 6 bytes encoded (%C3%A9).
    let keys = keys();
    let page = format!("https://example.com/{}", "é".repeat(200));
    assert!(page.len() < MAX_PAGE_URL_BYTES);
    assert!(matches!(
        keys.unsubscribe_url("news", 1, &page),
        Err(Error::InvalidEmailInput)
    ));
    let short = format!("https://example.com/{}", "é".repeat(10));
    let url = keys.unsubscribe_url("news", 1, &short).unwrap();
    assert!(url.contains("%C3%A9") && unsubscribe_headers(&url).is_ok());
}

#[test]
fn the_headers_refuse_a_user_a_fragment_and_non_ascii() {
    for bad in [
        "https://u:p@example.com/x?t=1",
        "https://u@example.com/x?t=1",
        "https://example.com/x?t=1#frag",
        "https://example.com/x?t=1#",
        "https://example.com/é?t=1",
    ] {
        assert!(
            matches!(unsubscribe_headers(bad), Err(Error::InvalidEmailInput)),
            "{bad}"
        );
    }
}
