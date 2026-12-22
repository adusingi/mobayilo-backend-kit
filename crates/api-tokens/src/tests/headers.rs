//! Reading the token from `Authorization: Bearer` and `X-API-Key`.

use super::*;
use crate::Error;
use crate::digest::of_text;

fn read(authorization: Option<&str>, key: Option<&str>) -> Result<Option<[u8; 32]>, Error> {
    format()
        .from_headers(authorization, key)
        .map(|found| found.map(|token| token.digest))
}

#[test]
fn bearer_or_api_key_gives_the_token() {
    let text = token();
    let digest = Some(of_text(&text));
    let bearer = format!("Bearer {text}");
    assert_eq!(read(Some(&bearer), None), Ok(digest));
    assert_eq!(read(None, Some(&text)), Ok(digest));
    assert_eq!(
        read(Some(&bearer), Some(&text)),
        Ok(digest),
        "same token twice"
    );
    for scheme in ["bearer", "BEARER", "BeArEr"] {
        let value = format!("{scheme} {text}");
        assert_eq!(read(Some(&value), None), Ok(digest), "{scheme}");
    }
    let spaces = format!("Bearer   {text}");
    assert_eq!(read(Some(&spaces), None), Ok(digest), "1*SP");
}

#[test]
fn no_token_is_not_an_error() {
    let text = token();
    assert_eq!(read(None, None), Ok(None));
    let basic = format!("Basic {text}");
    assert_eq!(read(Some(&basic), None), Ok(None), "another scheme");
    assert_eq!(read(Some("Bearerx abc"), None), Ok(None), "another scheme");
    assert_eq!(
        read(Some(&basic), Some(&text)),
        Ok(Some(of_text(&text))),
        "X-API-Key beside another scheme"
    );
}

#[test]
fn two_different_tokens_are_refused() {
    let first = token();
    let second = format!("{PREFIX}{}", "Zz09".repeat(8));
    let bearer = format!("Bearer {first}");
    assert_eq!(read(Some(&bearer), Some(&second)), Err(Error::TwoTokens));
}

#[test]
fn a_malformed_header_is_refused() {
    let text = token();
    let joined = format!("Bearer {text}, Bearer {text}");
    let tab = format!("Bearer\t{text}");
    let trailing = format!("Bearer {text} ");
    let wrong = format!("Bearer {}", &text[1..]);
    for bad in [
        "Bearer",
        "Bearer ",
        "Bearer    ",
        &joined,
        &tab,
        &trailing,
        &wrong,
    ] {
        assert_eq!(read(Some(bad), None), Err(Error::MalformedToken), "{bad:?}");
    }
    let joined_key = format!("{text}, {text}");
    for bad in ["", " ", &joined_key, &text[1..]] {
        assert_eq!(read(None, Some(bad)), Err(Error::MalformedToken), "{bad:?}");
    }
    let bearer = format!("Bearer {text}");
    assert_eq!(
        read(Some(&bearer), Some("bad")),
        Err(Error::MalformedToken),
        "a malformed second header is never ignored"
    );
}
