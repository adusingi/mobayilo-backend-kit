//! A tool input as the command line that gives it: for the next page, for
//! the example in the help, and for the question before a dangerous call.

use cli_base::shell_word;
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
            let word = shell_word(&text)?;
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
