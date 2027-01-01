//! No error carries a token, digest, principal or bound value.

use super::*;
use crate::sql::{self, CreateMode};
use crate::{Error, Permissions, TokenDigest};

const ERRORS: [Error; 7] = [
    Error::InvalidPrefix,
    Error::MalformedToken,
    Error::TwoTokens,
    Error::InvalidDigest,
    Error::InvalidInput,
    Error::InvalidTime,
    Error::Random,
];

#[test]
fn errors_hold_no_value_of_the_request() {
    let text = token();
    let secret = &text[PREFIX.len()..];
    let email = "person@example.com";
    let failures = [
        format().parse(&format!("{text}x")).err(),
        format()
            .from_headers(
                Some(&format!("Bearer {text}")),
                Some(&format!("{PREFIX}{}", "Q".repeat(32))),
            )
            .err(),
        TokenDigest::from_hex(&format!("{}G", &secret[..31])).err(),
        TokenFormat::new(&text).err(),
        sql::revoke("app-a", &format!("{email} "), 1, 1).err(),
        Permissions::new([secret]).err(),
    ];
    let new = format().generate().unwrap();
    let created = sql::create(
        "app-a",
        email,
        &new,
        "",
        &Permissions::default(),
        CreateMode::Replace { newest_seen: None },
        1,
    )
    .err();
    for error in failures.into_iter().chain([created]) {
        let error = error.unwrap();
        assert!(ERRORS.contains(&error));
        for shown in [format!("{error:?}"), error.to_string()] {
            for value in [secret, email, new.reveal(), &new.reveal()[PREFIX.len()..]] {
                assert!(!shown.contains(value), "{shown}");
            }
        }
    }
    for error in ERRORS {
        let shown = error.to_string();
        assert!(!shown.is_empty() && shown.is_ascii(), "{shown}");
    }
}
