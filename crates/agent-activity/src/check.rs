//! The two rules for a value: who and when is refused, other text is kept.

use crate::{Error, LATEST_UNIX_SECONDS, MAX_ID};
use std::borrow::Cow;

/// The longest app or principal, in bytes, as in `api-tokens`.
const MAX_SCOPE_BYTES: usize = 255;
/// The end of a text that was cut.
const CUT: char = '\u{2026}';

/// An app or a principal: 1 to 255 visible ASCII bytes (no space).
pub(crate) fn scope(value: &str) -> Result<&str, Error> {
    let visible = value.bytes().all(|byte| byte.is_ascii_graphic());
    ((1..=MAX_SCOPE_BYTES).contains(&value.len()) && visible)
        .then_some(value)
        .ok_or(Error::InvalidInput)
}

/// A row id: 1 to [`MAX_ID`].
pub(crate) fn id(id: i64) -> Result<i64, Error> {
    (1..=MAX_ID)
        .contains(&id)
        .then_some(id)
        .ok_or(Error::InvalidInput)
}

/// A time in Unix seconds: 0 or more and below [`LATEST_UNIX_SECONDS`].
pub(crate) fn time(seconds: i64) -> Result<i64, Error> {
    (0..LATEST_UNIX_SECONDS)
        .contains(&seconds)
        .then_some(seconds)
        .ok_or(Error::InvalidTime)
}

/// `value` in at most `max` bytes, without a character that can break a line
/// or turn the direction of a page. It changes only what it must.
pub(crate) fn kept(value: &str, max: usize) -> Cow<'_, str> {
    if value.len() <= max && !value.chars().any(unsafe_to_show) {
        return Cow::Borrowed(value);
    }
    let mut text = String::new();
    for c in value.chars() {
        text.push(if unsafe_to_show(c) { '\u{fffd}' } else { c });
        if text.len() > max {
            while text.len() + CUT.len_utf8() > max {
                text.pop();
            }
            text.push(CUT);
            break;
        }
    }
    Cow::Owned(text)
}

/// Control characters, the line and paragraph separators, and the marks that
/// change the direction of text.
fn unsafe_to_show(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_and_when_is_refused_and_never_changed() {
        assert_eq!(scope("person@example.com"), Ok("person@example.com"));
        assert!(scope(&"a".repeat(255)).is_ok());
        for bad in ["", "a b", "caf\u{e9}", "a\nb", &"a".repeat(256)] {
            assert_eq!(scope(bad), Err(Error::InvalidInput), "{bad:?}");
        }
        assert_eq!((id(1), id(MAX_ID)), (Ok(1), Ok(MAX_ID)));
        for bad in [0, -1, MAX_ID + 1] {
            assert_eq!(id(bad), Err(Error::InvalidInput), "{bad}");
        }
        assert_eq!(time(0), Ok(0));
        for bad in [-1, LATEST_UNIX_SECONDS, 1_798_761_600_000] {
            assert_eq!(time(bad), Err(Error::InvalidTime), "{bad}");
        }
    }

    #[test]
    fn good_text_stays_and_is_not_copied() {
        for good in ["", "Night job \u{e9} \u{1f642}", "12345678"] {
            assert!(matches!(kept(good, 20), Cow::Borrowed(text) if text == good));
        }
        assert_eq!(kept("12345678", 8), "12345678");
    }

    #[test]
    fn long_text_is_cut_on_a_character_and_says_so() {
        assert_eq!(kept("123456789", 8), "12345\u{2026}");
        // The emoji has four bytes and does not fit before the mark.
        assert_eq!(kept("123\u{1f642}456", 8), "123\u{2026}");
        for max in 3..40 {
            let text = kept(&"a\u{e9}\u{1f642}\n".repeat(20), max).into_owned();
            assert!(text.len() <= max && text.ends_with(CUT), "{max}: {text}");
        }
    }

    #[test]
    fn a_character_that_a_page_must_not_show_is_replaced() {
        for bad in
            "\0\n\r\t\u{7f}\u{9b}\u{61c}\u{200e}\u{200f}\u{2028}\u{2029}\u{202e}\u{2066}\u{2069}"
                .chars()
        {
            assert_eq!(kept(&format!("a{bad}b"), 20), "a\u{fffd}b", "{bad:?}");
        }
    }
}
