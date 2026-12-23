//! [`Form`]: a name and its fields, checked by `const` code, so that a
//! wrong definition stops the build when the form is a `const`.

use crate::definition::{
    CHECKBOX_VALUE, Choice, DefinitionError, Field, Kind, MAX_CHOICES, MAX_FIELD_CHARS, MAX_FIELDS,
    MAX_FORM_NAME_BYTES, MAX_NAME_BYTES, RESERVED_NAMES,
};

/// One form: a name and its fields, in the order of the page.
///
/// ```
/// use forms::{Field, Form};
///
/// const CONTACT: Form = Form::new("contact", &[
///     Field::line("name", "Your name").required().chars(2, 80).autocomplete("name"),
///     Field::email("email", "Your email address").required(),
///     Field::text("message", "Message").required().chars(10, 3_000),
/// ]);
/// assert_eq!(CONTACT.name(), "contact");
/// ```
///
/// A wrong definition does not compile:
///
/// ```compile_fail
/// use forms::{Field, Form};
/// const BAD: Form = Form::new("contact", &[Field::line("a", "A"), Field::line("a", "B")]);
/// let _ = BAD;
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    name: &'static str,
    fields: &'static [Field],
}

impl Form {
    /// The form `name` (1 to 32 bytes of `a`–`z`, `0`–`9`, `_`, `-`: also
    /// a valid Turnstile action) with `fields`.
    ///
    /// # Panics
    ///
    /// When the definition is wrong (see [`DefinitionError`]). In a `const`
    /// this is an error at build time.
    pub const fn new(name: &'static str, fields: &'static [Field]) -> Self {
        match Self::try_new(name, fields) {
            Ok(form) => form,
            Err(error) => panic!("{}", error.text()),
        }
    }

    /// The same as [`Form::new`] without a panic: for a form that is not a
    /// `const`, or to check a definition in one test call.
    ///
    /// # Errors
    ///
    /// The first rule that the definition breaks.
    pub const fn try_new(
        name: &'static str,
        fields: &'static [Field],
    ) -> Result<Self, DefinitionError> {
        if !name_ok(name, true) || name.len() > MAX_FORM_NAME_BYTES {
            return Err(DefinitionError::FormName);
        }
        if fields.is_empty() || fields.len() > MAX_FIELDS {
            return Err(DefinitionError::FieldCount);
        }
        let mut index = 0;
        while index < fields.len() {
            let field = &fields[index];
            if let Err(error) = check_field(field) {
                return Err(error);
            }
            let mut other = 0;
            while other < index {
                if same(fields[other].name, field.name) {
                    return Err(DefinitionError::RepeatedName);
                }
                other += 1;
            }
            index += 1;
        }
        Ok(Self { name, fields })
    }

    /// The form name. The stamp and the daily limits are bound to it.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The fields, in the order of the page.
    pub const fn fields(&self) -> &'static [Field] {
        self.fields
    }

    /// The largest urlencoded body that a person can send with this form,
    /// in bytes: every field at its longest, each character encoded in the
    /// longest way (4 bytes of UTF-8, each as `%XX`), with the stamp, the
    /// trap field and a Turnstile token. Check `Content-Length` against it
    /// before you read the body; [`Form::receive`] refuses a longer body.
    pub const fn max_body_bytes(&self) -> usize {
        // name=value& for the stamp, the trap, and a Turnstile token of at
        // most 2 048 characters (Cloudflare's limit), each byte as %XX.
        let mut total = 256 + 64 * 3 + 2_048 * 3 + 64;
        let mut index = 0;
        while index < self.fields.len() {
            let field = &self.fields[index];
            total += field.name.len() + 2 + field.max_chars as usize * 12;
            index += 1;
        }
        total
    }

    /// The most bytes of UTF-8 that the checked values can have together:
    /// each field at its longest, 4 bytes for each character. Compare it
    /// with the size limit of the message that carries the values, for
    /// example in a `const` assertion against
    /// `mail_delivery::MAX_MESSAGE_BYTES`.
    pub const fn max_value_bytes(&self) -> usize {
        let mut total = 0;
        let mut index = 0;
        while index < self.fields.len() {
            total += self.fields[index].max_chars as usize * 4;
            index += 1;
        }
        total
    }

    /// The field called `name`, if the form has one.
    pub fn field(&self, name: &str) -> Option<&'static Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// The index of the field called `name`.
    pub(crate) fn position(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|field| field.name == name)
    }
}

const fn check_field(field: &Field) -> Result<(), DefinitionError> {
    if !name_ok(field.name, false) || reserved(field.name) {
        return Err(DefinitionError::FieldName);
    }
    if !label_ok(field.label) {
        return Err(DefinitionError::Label);
    }
    if field.max_chars == 0
        || field.max_chars > MAX_FIELD_CHARS
        || field.min_chars > field.max_chars
    {
        return Err(DefinitionError::Lengths);
    }
    if let Some(token) = field.autocomplete
        && !autocomplete_ok(token)
    {
        return Err(DefinitionError::Autocomplete);
    }
    match field.kind {
        Kind::Choice(choices) => check_choices(choices, field.max_chars),
        Kind::Checkbox => check_checkbox(field),
        _ => Ok(()),
    }
}

/// A box has the lengths of [`CHECKBOX_VALUE`], no link limit and no
/// `autocomplete`.
const fn check_checkbox(field: &Field) -> Result<(), DefinitionError> {
    if field.min_chars != 0
        || field.max_chars as usize != CHECKBOX_VALUE.len()
        || field.max_links.is_some()
        || field.autocomplete.is_some()
    {
        return Err(DefinitionError::Checkbox);
    }
    Ok(())
}

const fn check_choices(choices: &[Choice], max: u32) -> Result<(), DefinitionError> {
    if choices.is_empty() || choices.len() > MAX_CHOICES {
        return Err(DefinitionError::Choices);
    }
    let mut index = 0;
    while index < choices.len() {
        let choice = &choices[index];
        // Bytes bound characters: a value of `max` bytes fits.
        if choice.value.is_empty() || choice.value.len() > max as usize {
            return Err(DefinitionError::Choices);
        }
        if !label_ok(choice.label) {
            return Err(DefinitionError::Label);
        }
        let mut other = 0;
        while other < index {
            if same(choices[other].value, choice.value) {
                return Err(DefinitionError::Choices);
            }
            other += 1;
        }
        index += 1;
    }
    Ok(())
}

/// 1 to 64 bytes of `a`–`z`, `0`–`9`, `_`, and `-` when `dash` is true.
const fn name_ok(name: &str, dash: bool) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_NAME_BYTES {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        let b = bytes[index];
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || (dash && b == b'-')) {
            return false;
        }
        index += 1;
    }
    true
}

/// Not empty, and no character below U+0020 or U+007F.
const fn label_ok(label: &str) -> bool {
    let bytes = label.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] < 0x20 || bytes[index] == 0x7F {
            return false;
        }
        index += 1;
    }
    true
}

const fn autocomplete_ok(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.is_empty() || bytes.len() > 100 {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        let b = bytes[index];
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b' ') {
            return false;
        }
        index += 1;
    }
    true
}

const fn reserved(name: &str) -> bool {
    let mut index = 0;
    while index < RESERVED_NAMES.len() {
        if same(RESERVED_NAMES[index], name) {
            return true;
        }
        index += 1;
    }
    false
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}
