//! Making tokens, and refusing every malformed shape before a hash.

use super::*;
use crate::digest::of_text;
use crate::{Error, HINT_CHARS, MAX_PREFIX_BYTES, SECRET_CHARS};

#[test]
fn a_new_token_is_the_prefix_and_32_base64url_characters() {
    let format = format();
    let first = format.generate().unwrap();
    let second = format.generate().unwrap();
    assert_ne!(first.reveal(), second.reveal(), "192 random bits each time");
    for new in [&first, &second] {
        let text = new.reveal();
        assert_eq!(text.len(), PREFIX.len() + SECRET_CHARS);
        assert!(text.starts_with(PREFIX));
        assert!(format.parse(text).is_ok(), "a new token parses");
        assert_eq!(new.digest, of_text(text), "SHA-256 of the full text");
        assert_eq!(new.hint().as_str(), &text[..PREFIX.len() + HINT_CHARS]);
    }
}

#[test]
fn the_stored_digest_is_sha256_of_the_full_token_text() {
    // Another system that stores lower-case hex SHA-256 of the full text
    // finds the same digest.
    let text = token();
    let digest = presented(&text).digest;
    assert_eq!(digest, of_text(&text));
    assert_ne!(
        digest,
        of_text(&text[PREFIX.len()..]),
        "the prefix is hashed too"
    );
}

#[test]
fn every_malformed_shape_is_refused() {
    let good = token();
    let secret = &good[PREFIX.len()..];
    let cases = [
        String::new(),
        PREFIX.to_owned(),
        secret.to_owned(),
        format!("{PREFIX}{}", &secret[1..]),
        format!("{good}A"),
        format!("{good}{}", "A".repeat(10_000)),
        format!("other_li_{secret}"),
        format!("APP_LIVE_{secret}"),
        format!("{PREFIX}{}=", &secret[1..]),
        format!("{PREFIX}{}+", &secret[1..]),
        format!("{PREFIX}{}/", &secret[1..]),
        format!("{PREFIX}{} ", &secret[1..]),
        format!(" {PREFIX}{}", &secret[1..]),
        format!("{PREFIX}{}\n", &secret[1..]),
        format!("{PREFIX}{}\u{0}", &secret[1..]),
        format!("{PREFIX}{}\u{e9}", &secret[2..]),
        format!("{}{secret}", &PREFIX[1..]),
    ];
    for bad in &cases {
        assert!(
            matches!(format().parse(bad), Err(Error::MalformedToken)),
            "{bad:?}"
        );
    }
}

#[test]
fn a_prefix_is_short_lower_case_ascii() {
    for good in ["a", "app_live_", "x1_", &"p".repeat(MAX_PREFIX_BYTES)] {
        assert_eq!(TokenFormat::new(good).unwrap().prefix(), good);
    }
    let long = "p".repeat(MAX_PREFIX_BYTES + 1);
    for bad in [
        "",
        "App_",
        "app-live_",
        "app live_",
        "app.",
        "caf\u{e9}_",
        &long,
    ] {
        assert_eq!(TokenFormat::new(bad), Err(Error::InvalidPrefix), "{bad:?}");
    }
}

#[test]
fn an_import_hint_is_the_prefix_and_at_most_four_characters() {
    let format = format();
    for good in [
        PREFIX.to_owned(),
        format!("{PREFIX}A"),
        format!("{PREFIX}Ab-_"),
    ] {
        assert_eq!(format.hint(&good).unwrap().as_str(), good);
    }
    let bad = [
        String::new(),
        "Ab-_".to_owned(),
        format!("{PREFIX}Ab-_c"),
        format!("{PREFIX}A=="),
        format!("other_{}", "Ab"),
        token(),
    ];
    for bad in &bad {
        assert!(
            matches!(format.hint(bad), Err(Error::InvalidInput)),
            "{bad:?}"
        );
    }
}
