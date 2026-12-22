//! The one rule for host display text: the sender name and the subject.
//!
//! The text goes in a JSON field, so `<`, `@` and quotes are allowed. What
//! is refused are the characters that break a header line or hide what a
//! reader sees: control characters, U+2028 and U+2029, the zero-width
//! space U+200B, the byte order mark U+FEFF, and the bidi embeddings,
//! overrides and isolates (U+202A to U+202E, U+2066 to U+2069). The
//! joiners U+200C and U+200D and the marks U+200E and U+200F stay: real
//! languages and emoji sequences need them.

/// True when `value` has no character that the rule refuses.
pub(crate) fn display_text(value: &str) -> bool {
    !value.chars().any(refused)
}

/// A display name: 1 to `maximum` bytes, no leading or trailing space, and
/// the rule of [`display_text`].
pub(crate) fn display_name(value: &str, maximum: usize) -> bool {
    (1..=maximum).contains(&value.len()) && value == value.trim() && display_text(value)
}

fn refused(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}'
                | '\u{2029}'
                | '\u{200B}'
                | '\u{FEFF}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        )
}
