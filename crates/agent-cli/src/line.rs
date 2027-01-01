//! A tool input as the command line that gives it: for the next page, for
//! the example in the help, and for the question before a dangerous call.

use cli_base::plain;
use serde_json::{Map, Value};

use crate::field::Field;
use crate::schema::Kind;

/// The arguments that give `input`, the positional ones last. `None` when a
/// value cannot be written in a command.
pub(crate) fn arguments(fields: &[Field], input: &Map<String, Value>) -> Option<Vec<String>> {
    let mut flags = Vec::new();
    let mut words = Vec::new();
    let mut dash = false;
    for field in fields {
        let Some(value) = field.value_in(input) else {
            continue;
        };
        let (flag, empty) = (&field.flag, value.as_array().is_some_and(Vec::is_empty));
        if field.clear && (value.is_null() || empty) {
            flags.push(format!("--clear-{flag}"));
            continue;
        }
        let texts: Vec<String> = match (&field.kind, value) {
            (Kind::List(_), Value::Array(items)) => items.iter().map(text).collect(),
            (Kind::Json, value) => vec![value.to_string()],
            (_, Value::Null) => continue,
            (_, value) => vec![text(value)],
        };
        for text in texts {
            let word = word(&text)?;
            if field.index.is_some() {
                dash |= text.starts_with('-');
                words.push((field.index, word));
            } else if field.kind == Kind::YesNo && text == "true" {
                flags.push(format!("--{flag}"));
            } else if field.kind == Kind::YesNo || text.starts_with('-') {
                // A separate word with a dash would be another flag.
                flags.push(format!("--{flag}={word}"));
            } else {
                flags.push(format!("--{flag} {word}"));
            }
        }
    }
    words.sort_by_key(|(index, _)| *index);
    if dash {
        flags.push("--".to_owned());
    }
    flags.extend(words.into_iter().map(|(_, word)| word));
    Some(flags)
}

/// The text of a value, without quotes around a string.
pub(crate) fn text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// `text` as one word for a shell, or `None` when it has a control character
/// or a direction mark: it would not be the same value after a copy.
fn word(text: &str) -> Option<String> {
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
    use super::{is_simple, word};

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
        ] {
            let word = word(text).unwrap();
            let line = format!("printf %s {word}");
            let run = std::process::Command::new("sh")
                .args(["-c", &line])
                .output();
            let run = run.unwrap();
            assert_eq!(String::from_utf8(run.stdout).unwrap(), text, "{word}");
            assert!(run.stderr.is_empty(), "{word}");
        }
    }

    #[test]
    fn a_text_with_a_control_character_gives_no_word() {
        for text in ["a\u{1b}[2Jb", "a\nb", "a\tb", "a\u{202e}b", "\u{9b}", "a\0"] {
            assert_eq!(word(text), None, "{text:?}");
        }
    }

    #[test]
    fn no_backslash_and_no_quote_is_inside_single_quotes() {
        assert_eq!(word("a\\'b").unwrap(), r#"'a'\\''"'"'b'"#);
    }
}
