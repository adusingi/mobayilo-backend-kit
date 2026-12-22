//! Text from the host, the registry or the caller, made safe for the place
//! where it goes: a header value, an error message, a URL path segment or
//! a shell word. Each rule lives here once.

/// `value` without control characters (C0, DEL and C1: CR, LF, NUL, tab
/// and the rest), so that a header value can never split a response or
/// start a new header. [`Response::header`](crate::Response::header) runs
/// every value through it.
pub(crate) fn header_value(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

/// Longest caller text that an error message repeats, in characters.
pub(crate) const MAX_REPEATED_CHARS: usize = 100;

/// The mark after caller text that [`cut`] shortened.
pub(crate) const CUT_MARK: &str = "… [cut]";

/// `text` as an error message may repeat it: at most
/// [`MAX_REPEATED_CHARS`] characters (cut on a character boundary), then
/// [`CUT_MARK`] when something was left out. A tool error must not fill a
/// model context or a log with the caller's text.
pub(crate) fn cut(text: &str) -> String {
    match text.char_indices().nth(MAX_REPEATED_CHARS) {
        None => text.to_owned(),
        Some((end, _)) => format!("{}{CUT_MARK}", &text[..end]),
    }
}

/// The bytes that a URL path segment keeps as they are: the unreserved
/// characters of RFC 3986 (`A-Z a-z 0-9 - . _ ~`). Every other byte is
/// percent-encoded, so a value cannot add a segment, a query or a quote.
const PATH_SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// `value` as one percent-encoded URL path segment.
pub(crate) fn path_segment(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, PATH_SEGMENT).to_string()
}

/// `word` as one POSIX shell word: in single quotes, each `'` written as
/// `'\''`. Inside single quotes the shell expands nothing (`$`, `` ` ``,
/// `\`), so the program gets `word` exactly.
pub(crate) fn shell_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::{CUT_MARK, cut, header_value, path_segment, shell_word};

    #[test]
    fn cut_keeps_100_characters_on_a_boundary() {
        let hundred = "日".repeat(100);
        assert_eq!(cut(&hundred), hundred);
        assert_eq!(cut(&format!("{hundred}x")), format!("{hundred}{CUT_MARK}"));
        assert_eq!(cut(""), "");
    }

    #[test]
    fn header_value_drops_c0_del_and_c1() {
        assert_eq!(header_value("a\r\n\t\u{0}\u{7f}\u{9b}b é"), "ab é");
    }

    #[test]
    fn shell_words_and_path_segments() {
        assert_eq!(shell_word("it's"), r"'it'\''s'");
        assert_eq!(shell_word(""), "''");
        assert_eq!(path_segment("a-b._~ c/d'"), "a-b._~%20c%2Fd%27");
    }
}
