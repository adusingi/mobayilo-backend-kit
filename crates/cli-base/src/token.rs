//! A token: its shape, and the one way to show it.

use std::fmt;

use crate::plain;

/// The characters of a token after its prefix that may be shown.
const SHOWN: usize = 4;
/// A token has at least this many characters after its prefix, so the shown
/// ones do not help to guess it.
const SHORTEST: usize = 16;

/// Where a token came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The variable [`App::token_variable`](crate::App::token_variable).
    Variable,
    /// The keychain of the operating system.
    Keychain,
}

impl Source {
    /// `variable` or `keychain`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Variable => "variable",
            Self::Keychain => "keychain",
        }
    }
}

/// A token. `Display` and `Debug` show only the prefix and 4 characters, and
/// only this crate can read the secret, to send it to the server.
#[derive(Clone, PartialEq, Eq)]
pub struct Token {
    secret: String,
    source: Source,
    shown: usize,
}

impl Token {
    /// `text` as a token, or `None` when it has not the shape of one: the
    /// prefix, then at least 16 characters that a bearer token can have.
    pub(crate) fn parse(text: &str, prefix: &str, source: Source) -> Option<Self> {
        let rest = text.strip_prefix(prefix)?;
        (rest.len() >= SHORTEST && rest.chars().all(is_token_char)).then(|| Self {
            secret: text.to_owned(),
            source,
            shown: prefix.len() + SHOWN,
        })
    }

    /// Where the token came from.
    #[must_use]
    pub const fn source(&self) -> Source {
        self.source
    }

    /// The secret itself.
    pub(crate) fn secret(&self) -> &str {
        &self.secret
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}…", &self.secret[..self.shown])
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Token({self}, {})", self.source.as_str())
    }
}

/// `text` as one line of plain text with no token in it: a token that a person
/// typed in the wrong place, or that a server sent back. First clean, then
/// mask: a character that is removed later could hide a token from the mask.
pub(crate) fn safe(text: &str, prefix: &str) -> String {
    let text = plain::line(text);
    // The two invisible characters that stay, because emoji need them.
    let bare = text.replace(['\u{200d}', '\u{fe0f}'], "");
    let masked = mask(&bare, prefix);
    if masked == bare { text } else { masked }
}

/// `text` with every token in it cut to the prefix and 4 characters.
fn mask(text: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        let (before, found) = rest.split_at(at + prefix.len());
        out.push_str(before);
        let end = found.find(|c| !is_token_char(c)).unwrap_or(found.len());
        if end >= SHORTEST {
            out.push_str(&found[..SHOWN]);
            out.push('…');
            rest = &found[end..];
        } else {
            rest = found;
        }
    }
    out.push_str(rest);
    out
}

/// A character of a bearer token (RFC 6750).
const fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~' | '+' | '/' | '=')
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "files_abcdEFGH0123456789-_xyz";

    #[test]
    fn a_token_shows_its_prefix_and_four_characters() {
        let token = Token::parse(SECRET, "files_", Source::Keychain).unwrap();
        assert_eq!(token.to_string(), "files_abcd…");
        assert_eq!(format!("{token:?}"), "Token(files_abcd…, keychain)");
        assert_eq!(token.secret(), SECRET);
    }

    #[test]
    fn another_shape_is_not_a_token() {
        for text in [
            "",
            "files_",
            "files_short",
            "other_abcdEFGH0123456789",
            "files_abcdEFGH0123456789 x",
            "files_abcdEFGH0123456789\n",
            "files_abcdEFGH0123456789é",
        ] {
            assert!(
                Token::parse(text, "files_", Source::Variable).is_none(),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_token_in_a_text_is_masked() {
        assert_eq!(
            mask(&format!("no \"{SECRET}\" and {SECRET}."), "files_"),
            "no \"files_abcd…\" and files_abcd…"
        );
        // A text that only looks like one stays.
        assert_eq!(mask("files_list files_ x", "files_"), "files_list files_ x");
        assert_eq!(mask(&format!("files_{SECRET}"), "files_"), "files_file…");
    }
}
