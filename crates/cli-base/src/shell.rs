//! A value as one word of a command line that a person can copy.

use crate::plain;

/// `text` as one word for a shell, or `None` when it has a control character
/// or an invisible one: it would not be the same value after a copy. On
/// Windows a text that needs quotes gives `None` too.
///
/// Use it for each value in a command that you show to a person.
#[must_use]
pub fn shell_word(text: &str) -> Option<String> {
    if plain::line(text) != text {
        return None;
    }
    if !text.is_empty() && text.chars().all(|c| is_simple(c, cfg!(windows))) {
        return Some(text.to_owned());
    }
    // cmd.exe does not know single quotes.
    if cfg!(windows) {
        return None;
    }
    // No quote and no backslash stays inside the single quotes, because fish
    // and PowerShell read them there in another way than sh.
    let mut word = "'".to_owned();
    for c in text.chars() {
        match c {
            '\'' => word.push_str("'\"'\"'"),
            '\\' => word.push_str("'\\\\'"),
            c => word.push(c),
        }
    }
    word.push('\'');
    Some(word)
}

/// A character that the shell reads as it is, without quotes. On Windows `%`
/// is not one: `cmd.exe` puts the value of a variable in the place of
/// `%NAME%`, so a server could ask for the token. `@` and `,` have a meaning
/// in PowerShell.
fn is_simple(c: char, windows: bool) -> bool {
    let marks = if windows { "-_./:+" } else { "-_./:@%+," };
    c.is_ascii_alphanumeric() || marks.contains(c)
}

#[cfg(all(test, unix))]
mod tests {
    use super::{is_simple, shell_word};

    #[test]
    fn a_variable_of_windows_is_not_a_simple_word() {
        for c in ['%', '@', ',', '^', '&', '$', ' '] {
            assert!(!is_simple(c, true), "{c:?}");
        }
        assert!("cursor-1_2./:+".chars().all(|c| is_simple(c, true)));
    }

    #[test]
    fn a_shell_reads_the_same_text_back() {
        for text in [
            "",
            "abc-1_2./:@%+,",
            "x; rm -rf ~",
            "$(id) `id` $HOME",
            "it's",
            "\\'; echo no; \\'",
            "~",
            "a b  c",
            "東京*?[a]{b,c}",
            "#no",
            "!!",
            "a=b",
            "=ls",
        ] {
            let word = shell_word(text).unwrap();
            let line = format!("printf %s {word}");
            // In zsh, `=ls` without quotes is the path of `ls`.
            for shell in ["sh", "zsh"] {
                let run = std::process::Command::new(shell)
                    .args(["-c", &line])
                    .output();
                let run = match run {
                    Err(e) if shell == "zsh" && e.kind() == std::io::ErrorKind::NotFound => {
                        continue;
                    }
                    run => run.unwrap(),
                };
                let read = String::from_utf8(run.stdout).unwrap();
                assert_eq!(read, text, "{shell} {word}");
                assert!(run.stderr.is_empty(), "{shell} {word}");
            }
        }
    }

    #[test]
    fn a_text_with_a_control_character_gives_no_word() {
        for text in ["a\u{1b}[2Jb", "a\nb", "a\tb", "a\u{202e}b", "\u{9b}", "a\0"] {
            assert_eq!(shell_word(text), None, "{text:?}");
        }
    }

    #[test]
    fn no_backslash_and_no_quote_is_inside_single_quotes() {
        assert_eq!(shell_word("a\\'b").unwrap(), r#"'a'\\''"'"'b'"#);
    }
}
