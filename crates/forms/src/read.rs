//! Reading a urlencoded `POST` body, and the checks of each field.

use crate::definition::{CHECKBOX_VALUE, Field, Kind};
use crate::entry::{Checked, Entry, Problem};
use crate::{Form, STAMP_FIELD, TRAP_FIELD, TURNSTILE_FIELD};

/// The fields of one body: the typed values (`None` when a field is
/// missing) and the fields of the crate.
pub(crate) struct Posted {
    pub(crate) values: Vec<Option<String>>,
    pub(crate) stamp: Option<String>,
    pub(crate) trap: Option<String>,
    pub(crate) turnstile: Option<String>,
}

/// Why a body cannot be read.
pub(crate) enum ReadError {
    /// Longer than [`Form::max_body_bytes`].
    TooLarge,
    /// A field of the form, or of the crate, comes twice.
    Repeated,
}

/// Reads `body`. A missing field is `None`; an unknown field is ignored; a
/// field that comes twice refuses the whole body, so two values can never
/// disagree.
pub(crate) fn read(form: &Form, body: &[u8]) -> Result<Posted, ReadError> {
    if body.len() > form.max_body_bytes() {
        return Err(ReadError::TooLarge);
    }
    let mut values: Vec<Option<String>> = vec![None; form.fields().len()];
    let (mut stamp, mut trap, mut turnstile) = (None, None, None);
    for (key, value) in form_urlencoded::parse(body) {
        let slot = match key.as_ref() {
            STAMP_FIELD => &mut stamp,
            TRAP_FIELD => &mut trap,
            TURNSTILE_FIELD => &mut turnstile,
            name => match form.position(name) {
                Some(index) => &mut values[index],
                None => continue,
            },
        };
        if slot.replace(value.into_owned()).is_some() {
            return Err(ReadError::Repeated);
        }
    }
    Ok(Posted {
        values,
        stamp,
        trap,
        turnstile,
    })
}

/// The typed values for the page: a missing field is empty.
pub(crate) fn typed(values: &[Option<String>]) -> Vec<String> {
    values
        .iter()
        .map(|v| v.clone().unwrap_or_default())
        .collect()
}

/// Checks every field. `Ok` holds the checked values; `Err` holds the typed
/// values with a problem for each field that has one.
pub(crate) fn check(form: &Form, values: &[Option<String>]) -> Result<Checked, Entry> {
    let mut checked = Vec::with_capacity(values.len());
    let mut problems = Vec::with_capacity(values.len());
    for (field, sent) in form.fields().iter().zip(values) {
        let result = match field.kind {
            Kind::Checkbox => check_box(field, sent.as_deref()),
            _ => check_field(field, sent.as_deref().unwrap_or("")),
        };
        match result {
            Ok(value) => {
                checked.push(value);
                problems.push(None);
            }
            Err(problem) => {
                checked.push(String::new());
                problems.push(Some(problem));
            }
        }
    }
    if problems.iter().any(Option::is_some) {
        Err(Entry::from_parts(form, typed(values), problems))
    } else {
        Ok(Checked::new(form, checked))
    }
}

/// The check of a box: missing is "no", exactly [`CHECKBOX_VALUE`] is
/// "yes", and any other value, also an empty one, is a problem.
fn check_box(field: &Field, sent: Option<&str>) -> Result<String, Problem> {
    match sent {
        None if field.required => Err(Problem::Unchecked),
        None => Ok(String::new()),
        Some(CHECKBOX_VALUE) => Ok(CHECKBOX_VALUE.to_owned()),
        Some(_) => Err(Problem::CheckboxValue),
    }
}

/// The checks of one field that is not a box, in order: empty, length,
/// kind, links.
pub(crate) fn check_field(field: &Field, typed: &str) -> Result<String, Problem> {
    let value = normalize(field.kind, typed);
    if value.is_empty() {
        return if field.required {
            Err(Problem::Required)
        } else {
            Ok(value)
        };
    }
    let chars = value.chars().count();
    if chars > field.max_chars as usize {
        return Err(Problem::TooLong {
            max: field.max_chars,
        });
    }
    if chars < field.min_chars as usize {
        return Err(Problem::TooShort {
            min: field.min_chars,
        });
    }
    let value = match field.kind {
        Kind::Email => email(&value)?,
        Kind::Choice(choices) if !choices.iter().any(|choice| choice.value == value) => {
            return Err(Problem::Choice);
        }
        _ => value,
    };
    if let Some(max) = field.counts_links()
        && count_links(&value) > max
    {
        return Err(Problem::TooManyLinks { max });
    }
    Ok(value)
}

/// The value as the HTML value sanitization does it, and stricter: a text
/// of many lines has its line breaks as `\n` and loses NUL characters;
/// every other kind loses every control character (also U+0085) and the
/// line and paragraph separators U+2028 and U+2029, so a value of one line
/// cannot start a new line where it is shown. Then white space at both
/// ends goes.
fn normalize(kind: Kind, typed: &str) -> String {
    let value: String = match kind {
        Kind::Text => typed
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\0', ""),
        _ => typed.chars().filter(|c| !one_line_break(*c)).collect(),
    };
    value.trim().to_owned()
}

/// A character that a field of one line never keeps.
fn one_line_break(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// The address in lowercase, when `mail-delivery` accepts it as reply-to.
fn email(value: &str) -> Result<String, Problem> {
    let lower = value.to_ascii_lowercase();
    let accepted =
        mail_delivery::Message::new("forms-check", "check@example.com", "check", "check", None)
            .and_then(|message| message.with_reply_to(lower.as_str()))
            .is_ok();
    if accepted {
        Ok(lower)
    } else {
        Err(Problem::Email)
    }
}

/// The links in `text`: each `http://`, `https://` and `www.`, in any
/// case; a `www.` directly after `://` is part of the same link.
pub(crate) fn count_links(text: &str) -> u32 {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let (mut index, mut count) = (0, 0_u32);
    while index < bytes.len() {
        let rest = &bytes[index..];
        if rest.starts_with(b"https://") {
            index += 8;
        } else if rest.starts_with(b"http://") {
            index += 7;
        } else if rest.starts_with(b"www.") {
            index += 4;
            if bytes[..index - 4].ends_with(b"://") {
                continue;
            }
        } else {
            index += 1;
            continue;
        }
        count = count.saturating_add(1);
    }
    count
}
