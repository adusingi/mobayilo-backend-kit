//! Checks of the text and numbers that the host binds. Each check refuses
//! instead of changing the value, and no error carries the value.

use crate::{Error, LATEST_UNIX_SECONDS, MAX_NAME_BYTES};

/// The longest permission name, in bytes.
pub const MAX_PERMISSION_BYTES: usize = 64;
/// The longest app or principal, in bytes.
pub(crate) const MAX_SCOPE_BYTES: usize = 255;
/// Ids and other integers stay below 2^53, so a JavaScript number (a D1
/// binding on a Worker) holds them exactly.
pub(crate) const JS_SAFE_LIMIT: i64 = 1 << 53;

/// An app or a principal: 1 to 255 visible ASCII bytes (no space).
pub(crate) fn scope(value: &str) -> Result<&str, Error> {
    let bytes = value.as_bytes();
    let visible = bytes.iter().all(u8::is_ascii_graphic);
    (!bytes.is_empty() && bytes.len() <= MAX_SCOPE_BYTES && visible)
        .then_some(value)
        .ok_or(Error::InvalidInput)
}

/// A token name: 1 to [`MAX_NAME_BYTES`] bytes of UTF-8, with no control
/// character and not only white space.
pub(crate) fn name(value: &str) -> Result<&str, Error> {
    let fits = !value.is_empty() && value.len() <= MAX_NAME_BYTES;
    let clean = !value.chars().any(char::is_control);
    let visible = value.chars().any(|c| !c.is_whitespace());
    (fits && clean && visible)
        .then_some(value)
        .ok_or(Error::InvalidInput)
}

/// A permission name: 1 to [`MAX_PERMISSION_BYTES`] bytes of `a`–`z`,
/// `0`–`9`, `-`, `_` and `:`.
pub(crate) fn permission(value: &str) -> Result<&str, Error> {
    let allowed = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b':');
    let fits = (1..=MAX_PERMISSION_BYTES).contains(&value.len());
    (fits && value.bytes().all(allowed))
        .then_some(value)
        .ok_or(Error::InvalidInput)
}

/// A time in Unix seconds: 0 or more and below [`LATEST_UNIX_SECONDS`].
pub(crate) fn time(seconds: i64) -> Result<i64, Error> {
    (0..LATEST_UNIX_SECONDS)
        .contains(&seconds)
        .then_some(seconds)
        .ok_or(Error::InvalidTime)
}

/// A row id: 1 or more and below 2^53.
pub(crate) fn id(id: i64) -> Result<i64, Error> {
    (1..JS_SAFE_LIMIT)
        .contains(&id)
        .then_some(id)
        .ok_or(Error::InvalidInput)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_is_visible_ascii_and_bounded() {
        assert!(scope("app-a").is_ok());
        assert!(scope(&"a".repeat(255)).is_ok());
        for bad in ["", "a b", "caf\u{e9}", "a\nb"] {
            assert_eq!(scope(bad), Err(Error::InvalidInput), "{bad:?}");
        }
        assert_eq!(scope(&"a".repeat(256)), Err(Error::InvalidInput));
    }

    #[test]
    fn name_refuses_control_characters_and_blank_text() {
        assert!(name("CI deploy \u{2014} caf\u{e9}").is_ok());
        assert!(name(&"n".repeat(MAX_NAME_BYTES)).is_ok());
        for bad in ["", "   ", "a\u{0}b", "line\nbreak", "\u{7f}"] {
            assert_eq!(name(bad), Err(Error::InvalidInput), "{bad:?}");
        }
        assert_eq!(name(&"n".repeat(101)), Err(Error::InvalidInput));
    }

    #[test]
    fn time_is_unix_seconds_and_milliseconds_are_refused() {
        assert_eq!(time(0), Ok(0));
        assert_eq!(time(1_766_000_000), Ok(1_766_000_000));
        assert_eq!(time(-1), Err(Error::InvalidTime));
        assert_eq!(time(1_766_000_000_000), Err(Error::InvalidTime));
        assert_eq!(time(LATEST_UNIX_SECONDS), Err(Error::InvalidTime));
    }

    #[test]
    fn id_is_positive_and_a_safe_javascript_number() {
        assert_eq!(id(1), Ok(1));
        assert_eq!(id(JS_SAFE_LIMIT - 1), Ok(JS_SAFE_LIMIT - 1));
        for bad in [0, -1, JS_SAFE_LIMIT, i64::MAX] {
            assert_eq!(id(bad), Err(Error::InvalidInput), "{bad}");
        }
    }
}
