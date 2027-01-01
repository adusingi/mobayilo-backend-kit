#![allow(clippy::unwrap_used)]

use super::{Origin, query};
use crate::Error;

#[test]
fn an_origin_is_a_scheme_and_a_host() {
    for text in [
        "https://example.com",
        "https://api.example-1.com:8443",
        "http://localhost:8787",
        "http://127.0.0.1",
    ] {
        assert_eq!(Origin::new(text).unwrap().as_str(), text);
    }
}

#[test]
fn everything_else_is_refused() {
    for text in [
        "",
        "example.com",
        "https://",
        "https://:443",
        "https://example.com/",
        "https://example.com/path",
        "https://example.com?q",
        "https://user@example.com",
        "https://Example.com",
        "https://example.com:",
        "https://example.com:+1",
        "https://example.com:99999",
        "https://example.com:1:2",
        "https://example.com ",
        "http://example.com",
        "ftp://localhost",
    ] {
        assert_eq!(Origin::new(text), Err(Error::Origin), "{text}");
    }
}

#[test]
fn the_query_is_raw_and_ends_before_the_fragment() {
    for (url, expected) in [
        ("https://a.example/x?q=%20a&b=1?2", "q=%20a&b=1?2"),
        ("https://a.example/x?q=1#f?g", "q=1"),
        ("https://a.example/x#f?g", ""),
        ("https://a.example/x", ""),
    ] {
        assert_eq!(query(url), expected, "{url}");
    }
}
