//! Text from the host, the registry or the caller, made safe for the place
//! where it goes. Each rule lives here once.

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

#[cfg(test)]
mod tests {
    use super::{CUT_MARK, cut, header_value};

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
}
