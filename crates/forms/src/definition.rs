//! The one definition of a form: a `const` list of fields. The same
//! definition checks a `POST` ([`crate::Form::receive`]) and writes the HTML
//! ([`crate::Form::html`]), so the two cannot disagree.

/// The longest field name, in bytes.
pub const MAX_NAME_BYTES: usize = 64;
/// The longest form name, in bytes: the longest Turnstile action.
pub const MAX_FORM_NAME_BYTES: usize = 32;
/// The most fields in one form.
pub const MAX_FIELDS: usize = 32;
/// The longest value of one field, in characters.
pub const MAX_FIELD_CHARS: u32 = 20_000;
/// The most options of one choice.
pub const MAX_CHOICES: usize = 64;
/// The default most links in a field of one line or of many lines.
pub const DEFAULT_MAX_LINKS: u32 = 2;
/// The one value that a checked [`Kind::Checkbox`] sends. The crate writes
/// it in the HTML and accepts no other.
pub const CHECKBOX_VALUE: &str = "yes";
/// The longest value of a box: [`CHECKBOX_VALUE`], in characters.
const CHECKBOX_CHARS: u32 = CHECKBOX_VALUE.len() as u32;

/// The names that the crate uses itself; a field cannot have them.
pub(crate) const RESERVED_NAMES: [&str; 3] = [
    crate::STAMP_FIELD,
    crate::TRAP_FIELD,
    crate::TURNSTILE_FIELD,
];

/// One option of a [`Kind::Choice`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The value that the form sends.
    pub value: &'static str,
    /// The text that a person sees.
    pub label: &'static str,
}

/// What a field holds, and so its HTML control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One line of text: `<input type="text">`.
    Line,
    /// An email address: `<input type="email">`. The value is accepted only
    /// when `mail-delivery` accepts it as a reply-to address, and the
    /// checked value is in lowercase.
    Email,
    /// Text of many lines: `<textarea>`.
    Text,
    /// One of a fixed list: `<select>`.
    Choice(&'static [Choice]),
    /// A value that the app puts in the page and the person does not see:
    /// `<input type="hidden">`. It comes back in the `POST`, so it is
    /// **visitor input**: a visitor can send any value. It is checked like
    /// the others (lengths, links). Never trust it to route or label a
    /// message: use a [`Kind::Choice`] for a fixed list, or check it
    /// yourself. [`crate::Form::html`] shows its problem as an error at the
    /// start of the form.
    Hidden,
    /// One box, yes or no: `<input type="checkbox">`, then its label. It is
    /// never checked on a new page. A missing box is "no"; the value
    /// [`CHECKBOX_VALUE`] is "yes"; any other value is a problem. Read it
    /// with [`crate::Checked::checked`]. Lengths, links and `autocomplete`
    /// cannot be set on it: [`DefinitionError::Checkbox`].
    Checkbox,
}

/// One field of a form. Make it with the `const` functions, for example
/// `Field::line("name", "Your name").required().chars(2, 80)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The `name` of the control: 1 to 64 bytes of `a`–`z`, `0`–`9` and `_`.
    pub name: &'static str,
    /// The text of the `<label>`.
    pub label: &'static str,
    /// What the field holds.
    pub kind: Kind,
    /// An empty value is an error; a box must be checked.
    pub required: bool,
    /// The shortest value, in characters, when the value is not empty.
    pub min_chars: u32,
    /// The longest value, in characters.
    pub max_chars: u32,
    /// A short help text under the label, or `None`.
    pub hint: Option<&'static str>,
    /// The `autocomplete` token of the control, or `None`. An email field
    /// without one gets `email`.
    pub autocomplete: Option<&'static str>,
    /// The most links in the value (`http://`, `https://` or `www.`), or
    /// `None` for no limit. It applies to [`Kind::Line`] and [`Kind::Text`].
    pub max_links: Option<u32>,
}

impl Field {
    const fn new(name: &'static str, label: &'static str, kind: Kind, max: u32) -> Self {
        Self {
            name,
            label,
            kind,
            required: false,
            min_chars: 0,
            max_chars: max,
            hint: None,
            autocomplete: None,
            max_links: Some(DEFAULT_MAX_LINKS),
        }
    }

    /// One line of text, at most 200 characters, optional.
    pub const fn line(name: &'static str, label: &'static str) -> Self {
        Self::new(name, label, Kind::Line, 200)
    }

    /// An email address, at most 254 characters, optional.
    pub const fn email(name: &'static str, label: &'static str) -> Self {
        Self::new(name, label, Kind::Email, 254)
    }

    /// Text of many lines, at most 2 000 characters, optional.
    pub const fn text(name: &'static str, label: &'static str) -> Self {
        Self::new(name, label, Kind::Text, 2_000)
    }

    /// One of `choices`, optional.
    pub const fn choice(
        name: &'static str,
        label: &'static str,
        choices: &'static [Choice],
    ) -> Self {
        Self::new(name, label, Kind::Choice(choices), 200)
    }

    /// A hidden value, at most 200 characters. It is visitor input: see
    /// [`Kind::Hidden`].
    pub const fn hidden(name: &'static str) -> Self {
        Self::new(name, name, Kind::Hidden, 200)
    }

    /// One box, not checked, optional; with [`Field::required`] the box
    /// must be checked. See [`Kind::Checkbox`].
    ///
    /// ```
    /// use forms::{Field, Form};
    /// const NEWS: Form = Form::new("news", &[
    ///     Field::email("email", "Your email address").required(),
    ///     Field::checkbox("updates", "Send me the news"),
    /// ]);
    /// # let _ = NEWS;
    /// ```
    ///
    /// A length, a link limit or an `autocomplete` on a box does not
    /// compile:
    ///
    /// ```compile_fail
    /// use forms::{Field, Form};
    /// const BAD: Form = Form::new("news", &[Field::checkbox("a", "A").chars(1, 3)]);
    /// let _ = BAD;
    /// ```
    pub const fn checkbox(name: &'static str, label: &'static str) -> Self {
        let mut field = Self::new(name, label, Kind::Checkbox, CHECKBOX_CHARS);
        field.max_links = None;
        field
    }

    /// An empty value is an error; a box must be checked.
    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// The shortest and the longest value, in characters.
    pub const fn chars(mut self, min: u32, max: u32) -> Self {
        self.min_chars = min;
        self.max_chars = max;
        self
    }

    /// A short help text under the label.
    pub const fn hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// The `autocomplete` token, for example `name` or `organization`.
    pub const fn autocomplete(mut self, token: &'static str) -> Self {
        self.autocomplete = Some(token);
        self
    }

    /// The most links in the value; `None` turns the limit off.
    pub const fn links(mut self, max: Option<u32>) -> Self {
        self.max_links = max;
        self
    }

    /// Whether the link limit applies to this field.
    pub(crate) fn counts_links(&self) -> Option<u32> {
        match self.kind {
            Kind::Line | Kind::Text => self.max_links,
            _ => None,
        }
    }
}

/// Why a definition is wrong. [`crate::Form::new`] stops the build with
/// it when the form is a `const`; [`crate::Form::try_new`] returns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefinitionError {
    /// The form name is not 1 to 32 bytes of `a`–`z`, `0`–`9`, `_`, `-`.
    FormName,
    /// The form has no field, or more than [`MAX_FIELDS`].
    FieldCount,
    /// A field name is not 1 to 64 bytes of `a`–`z`, `0`–`9`, `_`, or is a
    /// name that the crate uses itself.
    FieldName,
    /// Two fields have the same name.
    RepeatedName,
    /// A label is empty, or has a character below U+0020.
    Label,
    /// The shortest length is above the longest, the longest is 0 or above
    /// [`MAX_FIELD_CHARS`], or a required field has a longest of 0.
    Lengths,
    /// A choice has no option, more than [`MAX_CHOICES`], an empty or
    /// repeated value, or a value longer than the longest length.
    Choices,
    /// An `autocomplete` token is empty or has a character other than
    /// `a`–`z`, `0`–`9`, `-` and space.
    Autocomplete,
    /// A [`Kind::Checkbox`] has a length, a link limit or an
    /// `autocomplete` token: none of them has a meaning for a box.
    Checkbox,
}

impl DefinitionError {
    /// The text of the panic at build time.
    pub(crate) const fn text(self) -> &'static str {
        match self {
            Self::FormName => "forms: the form name is not 1 to 32 bytes of a-z, 0-9, _ or -",
            Self::FieldCount => "forms: a form has 1 to 32 fields",
            Self::FieldName => "forms: a field name is not 1 to 64 bytes of a-z, 0-9, _",
            Self::RepeatedName => "forms: two fields have the same name",
            Self::Label => "forms: a label is empty or has a control character",
            Self::Lengths => {
                "forms: the shortest length is above the longest, or a length is out of range"
            }
            Self::Choices => "forms: a choice has no option, a repeated value or a value too long",
            Self::Autocomplete => "forms: an autocomplete token is not valid",
            Self::Checkbox => "forms: a checkbox has a length, a link limit or an autocomplete",
        }
    }
}

impl std::fmt::Display for DefinitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

impl std::error::Error for DefinitionError {}
