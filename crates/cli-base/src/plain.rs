//! Text of other people as plain text for a terminal: no control character,
//! no direction mark and no invisible character, and one line stays one line.
//!
//! [`Output`](crate::Output) uses these functions for all text for people.
//! In the data of `--json` the value stays, and such characters are written
//! as `\uXXXX`.

use serde_json::{Map, Value};

/// The most characters of a message of a server.
const SHORT: usize = 500;

/// `v` with [`line()`] on every string and every key, so a field that a view
/// prints tomorrow is covered too. Two keys that become the same keep the
/// value of the key that needed no change.
#[must_use]
pub fn value(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(line(s)),
        Value::Array(items) => Value::Array(items.iter().map(value).collect()),
        Value::Object(map) => {
            let (same, changed): (Vec<_>, Vec<_>) = map
                .iter()
                .map(|(key, v)| (line(key), key, v))
                .partition(|(clean, key, _)| clean == *key);
            let mut out = Map::new();
            for (clean, _, v) in same.into_iter().chain(changed) {
                out.entry(clean).or_insert_with(|| value(v));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// `text` for one line: a title, a name, a cell. Control characters,
/// direction marks and invisible characters are removed; whitespace with a
/// line break or a tab in it becomes one space (none at the ends). Other
/// spacing stays.
#[must_use]
pub fn line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Whitespace that is not written yet: what follows decides its form.
    let mut gap = String::new();
    for c in text.chars() {
        if is_break(c) || (c.is_whitespace() && !is_removed(c)) {
            gap.push(c);
        } else if !is_removed(c) {
            if !gap.contains(is_break) {
                out.push_str(&gap);
            } else if !out.is_empty() {
                out.push(' ');
            }
            gap.clear();
            out.push(c);
        }
    }
    if !gap.contains(is_break) {
        out.push_str(&gap);
    }
    out
}

/// As [`line()`], and at most 500 characters, with `…` at the end when it was
/// longer: for a text that a server puts in an error or in a note.
#[must_use]
pub fn short(text: &str) -> String {
    cut(line(text))
}

/// `text` in at most [`SHORT`] characters.
pub(crate) fn cut(text: String) -> String {
    if text.chars().nth(SHORT).is_none() {
        return text;
    }
    text.chars().take(SHORT - 1).chain(['…']).collect()
}

/// `text` for several lines that the program laid out itself (a table, a
/// summary): as [`line()`], but the line feeds and the spacing stay.
pub(crate) fn lines(text: &str) -> String {
    text.chars()
        .filter(|c| *c == '\n' || !is_removed(*c))
        .collect()
}

/// JSON text that is safe in a terminal and holds the same value: DEL, C1,
/// direction marks and invisible characters, which can only be inside a
/// string, are written as
/// `\uXXXX`. A carriage return, which can only be between two values, is a
/// space.
pub(crate) fn json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\r' => out.push(' '),
            '\n' | '\t' => out.push(c),
            c if is_removed(c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// A line break or a tab, with the Unicode line and paragraph separators.
fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}')
}

/// C0, DEL and C1 (`char::is_control`), and the characters that Unicode calls
/// "default ignorable": a person does not see them, and a program reads them.
/// The marks that change the direction of text are some of them. Two stay,
/// because emoji need them: U+200D and U+FE0F.
fn is_removed(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}' | '\u{200c}' | '\u{200e}' | '\u{200f}'
            | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}'
            | '\u{fe00}'..='\u{fe0e}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fff8}'
            | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Every character that must not reach a terminal.
    fn marks() -> impl Iterator<Item = char> {
        (0..0x20)
            .chain(0x7f..=0x9f)
            .chain([0x61c, 0x200e, 0x200f])
            .chain(0x202a..=0x202e)
            .chain(0x2066..=0x2069)
            .chain([0xad, 0x200b, 0x200c, 0x2060, 0xfeff, 0x3164, 0xfe0e])
            .chain(0xe0000..=0xe007f)
            .chain([0xe0100, 0xe01ef])
            .filter_map(char::from_u32)
    }

    #[test]
    fn every_character_that_a_person_cannot_see_is_removed() {
        for c in marks() {
            let text = format!("a{c}b");
            let want = if is_break(c) { "a b" } else { "ab" };
            assert_eq!(line(&text), want, "{c:?}");
            let want = if c == '\n' { "a\nb" } else { "ab" };
            assert_eq!(lines(&text), want, "{c:?}");
        }
    }

    #[test]
    fn json_keeps_the_value_and_loses_the_raw_character() {
        for c in marks() {
            let value = json!({ "k": format!("a{c}b") });
            let safe = json(&value.to_string());
            assert!(!safe.contains(is_removed), "{c:?}: {safe:?}");
            let again: Value = serde_json::from_str(&safe).unwrap();
            assert_eq!(again, value, "{c:?}");
        }
        assert_eq!(json("{\"a\":1,\r\n\"é\":2}"), "{\"a\":1, \n\"é\":2}");
    }

    #[test]
    fn a_line_break_or_tab_run_is_one_space() {
        for (text, want) in [
            ("one\r\n\r\n\ttwo", "one two"),
            ("one  \n  two", "one two"),
            ("one\n\u{1b}\n two", "one two"),
            ("one\u{2028}two\u{2029}three", "one two three"),
            ("\n one \n", "one"),
            ("\n\t", ""),
        ] {
            assert_eq!(line(text), want, "{text:?}");
        }
    }

    #[test]
    fn a_short_text_has_at_most_500_characters() {
        let long = "京".repeat(500);
        assert_eq!(short(&long), long);
        let cut = short(&format!("{long}x"));
        assert_eq!(cut, format!("{}…", "京".repeat(499)));
        assert_eq!(short(&cut), cut);
    }

    #[test]
    fn ordinary_text_does_not_change() {
        for text in [
            "",
            "L'été — 50 %",
            "two  spaces ",
            "東京　写真",
            "👩‍💻 dev",
            "I \u{2764}\u{fe0f} it",
            "مرحبا",
        ] {
            assert_eq!(line(text), text);
            assert_eq!(lines(text), text);
            assert_eq!(json(text), text);
        }
    }

    #[test]
    fn values_are_covered_at_every_depth() {
        let v = json!({ "a\u{7}": [{ "b\u{202e}": "x\n\u{1b}y" }, 1, null, true], "n": 1.5 });
        assert_eq!(
            value(&v),
            json!({ "a": [{ "b": "x y" }, 1, null, true], "n": 1.5 })
        );
        let twice = json!({ "\u{7}id": 2, "id": 1, "id\u{7}": 3 });
        assert_eq!(value(&twice), json!({ "id": 1 }));
    }
}
