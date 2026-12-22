//! The one rule for host display text: the sender name and the subject.
//!
//! The text goes in a JSON field, so `<`, `@` and quotes are allowed. What
//! is refused are the characters that break a header line or hide what a
//! reader sees: control characters, U+2028 and U+2029, the invisible
//! characters (soft hyphen U+00AD, Mongolian vowel separator U+180E,
//! zero-width space U+200B, word joiner and invisible operators U+2060 to
//! U+2064, byte order mark U+FEFF), the Arabic letter mark U+061C, and the
//! bidi embeddings, overrides and isolates (U+202A to U+202E, U+2066 to
//! U+2069). Since review 20 (L4) also the characters that show as nothing:
//! the Hangul fillers (U+115F, U+1160, U+3164, U+FFA0), the deprecated
//! format characters U+206A to U+206F, the interlinear annotations U+FFF9 to
//! U+FFFB and the Braille blank U+2800; and the tag characters U+E0000 to
//! U+E007F (so the flags of England, Scotland and Wales, which use tags, are
//! refused too; other flags are not). The joiners U+200C and U+200D and the
//! marks U+200E and U+200F stay: real languages and emoji sequences need them.
//!
//! The rule is a list, not a look-alike check: a name can still look like
//! another one (a Cyrillic letter for a Latin one, another space).
//!
//! [`is_display_text`] and [`clean_display_text`] give the rule to the host,
//! for a text that it shows elsewhere or keeps (for example a product name
//! that a user typed and that becomes the sender name).

/// True when `value` has no character that the rule for display text
/// refuses: the rule of the subject ([`crate::Message::new`]) and of the
/// sender name (`with_sender_name`), without their length limits. An empty
/// text is true.
#[must_use]
pub fn is_display_text(value: &str) -> bool {
    !value.chars().any(refused)
}

/// `value` without the characters that the rule for display text refuses
/// (they are removed, not replaced: `"A\nB"` gives `"AB"`), without white
/// space at either end, and cut to at most `max_bytes` bytes at a
/// character boundary. The result passes [`is_display_text`], and when it
/// is not empty and `max_bytes` is at most
/// [`crate::MAX_SENDER_NAME_BYTES`], it is a valid sender name and subject.
///
/// The cut can split a sequence of characters that shows as one sign (for
/// example an emoji with a joiner); check the result when that matters.
#[must_use]
pub fn clean_display_text(value: &str, max_bytes: usize) -> String {
    let kept: String = value.chars().filter(|c| !refused(*c)).collect();
    let kept = kept.trim();
    let mut end = kept.len().min(max_bytes);
    while !kept.is_char_boundary(end) {
        end -= 1;
    }
    kept[..end].trim_end().to_owned()
}

/// A display name: 1 to `maximum` bytes, no leading or trailing space, and
/// the rule of [`is_display_text`].
pub(crate) fn display_name(value: &str, maximum: usize) -> bool {
    (1..=maximum).contains(&value.len()) && value == value.trim() && is_display_text(value)
}

fn refused(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}'
                | '\u{2029}'
                | '\u{00AD}'
                | '\u{061C}'
                | '\u{180E}'
                | '\u{200B}'
                | '\u{2060}'..='\u{2064}'
                | '\u{FEFF}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{3164}'
                | '\u{FFA0}'
                | '\u{206A}'..='\u{206F}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{2800}'
                | '\u{E0000}'..='\u{E007F}'
        )
}
