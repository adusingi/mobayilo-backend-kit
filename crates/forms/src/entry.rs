//! What a person typed ([`Entry`]), what is wrong with it ([`Problem`]),
//! and the checked values ([`Checked`]). No `Debug` output shows a value:
//! it can hold a name, an address or a message.

use crate::Form;
use crate::definition::{CHECKBOX_VALUE, Field, Kind};

/// Why the value of one field is refused. The text for the page is
/// [`Problem::text`]; it never repeats the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The field is required and empty.
    Required,
    /// Fewer characters than the shortest length.
    TooShort {
        /// The shortest length, in characters.
        min: u32,
    },
    /// More characters than the longest length.
    TooLong {
        /// The longest length, in characters.
        max: u32,
    },
    /// Not an address that `mail-delivery` accepts as a reply-to.
    Email,
    /// Not one of the options.
    Choice,
    /// More links than the field allows.
    TooManyLinks {
        /// The most links.
        max: u32,
    },
    /// A required box is not checked.
    Unchecked,
    /// A box sent a value other than [`crate::CHECKBOX_VALUE`], or an
    /// empty value. The browser never does this; a changed page or a
    /// script can.
    CheckboxValue,
}

impl Problem {
    /// The text for the page, in English. An app can write its own from
    /// the variant.
    pub fn text(&self) -> String {
        match *self {
            Self::Required => "Fill in this field.".to_owned(),
            Self::TooShort { min } => format!("Use at least {min} characters."),
            Self::TooLong { max } => format!("Use at most {max} characters."),
            Self::Email => "Enter an email address in the form name@example.com.".to_owned(),
            Self::Choice => "Choose one of the options.".to_owned(),
            Self::TooManyLinks { max: 0 } => {
                "Remove the links (http://, https:// or www.) from this text.".to_owned()
            }
            Self::TooManyLinks { max } => {
                format!("Use at most {max} links (http://, https:// or www.). Remove the others.")
            }
            Self::Unchecked => "Check this box to continue.".to_owned(),
            Self::CheckboxValue => {
                "This box sent a value that is not valid. Check it again, or leave it unchecked."
                    .to_owned()
            }
        }
    }
}

/// The values of a form as the person typed them, and a problem for each
/// field, so a page can show them again. Its `Debug` shows only the form
/// name and the problems.
#[derive(Clone)]
pub struct Entry {
    form: Form,
    values: Vec<String>,
    problems: Vec<Option<Problem>>,
}

impl Entry {
    /// An empty entry: the first view of the page.
    pub fn new(form: &Form) -> Self {
        let count = form.fields().len();
        Self {
            form: *form,
            values: vec![String::new(); count],
            problems: vec![None; count],
        }
    }

    /// Sets the value of field `name` (for example a [`crate::Kind::Hidden`]
    /// value, or a value that the page fills in). `false` when the form has
    /// no such field. Set a box to [`crate::CHECKBOX_VALUE`] only when the
    /// person sent it (for example to show checked values again): a box
    /// that the app checks is not a consent.
    pub fn set(&mut self, name: &str, value: impl Into<String>) -> bool {
        match self.form.position(name) {
            Some(index) => {
                self.values[index] = value.into();
                true
            }
            None => false,
        }
    }

    /// The value of field `name`, as typed.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.form
            .position(name)
            .map(|index| self.values[index].as_str())
    }

    /// The problem of field `name`, if any.
    pub fn problem(&self, name: &str) -> Option<Problem> {
        self.form
            .position(name)
            .and_then(|index| self.problems[index])
    }

    /// Each field with a problem, in the order of the page.
    pub fn problems(&self) -> impl Iterator<Item = (&'static Field, Problem)> + '_ {
        self.form
            .fields()
            .iter()
            .zip(&self.problems)
            .filter_map(|(field, problem)| problem.map(|p| (field, p)))
    }

    /// Whether any field has a problem.
    pub fn has_problems(&self) -> bool {
        self.problems.iter().any(Option::is_some)
    }

    /// The form of this entry.
    pub fn form(&self) -> &Form {
        &self.form
    }

    pub(crate) fn from_parts(
        form: &Form,
        values: Vec<String>,
        problems: Vec<Option<Problem>>,
    ) -> Self {
        Self {
            form: *form,
            values,
            problems,
        }
    }
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let problems: Vec<(&str, Problem)> = self
            .problems()
            .map(|(field, problem)| (field.name, problem))
            .collect();
        f.debug_struct("Entry")
            .field("form", &self.form.name())
            .field("problems", &problems)
            .finish()
    }
}

/// The checked values of a form: trimmed, with the line breaks of a text
/// as `\n`, and an email address in lowercase. Its `Debug` shows only the
/// field names and the lengths.
#[derive(Clone)]
pub struct Checked {
    form: Form,
    values: Vec<String>,
}

impl Checked {
    pub(crate) fn new(form: &Form, values: Vec<String>) -> Self {
        Self {
            form: *form,
            values,
        }
    }

    /// The checked value of field `name`; `None` when the form has no such
    /// field. An optional field that was left empty is `Some("")`. For a
    /// box, use [`Checked::checked`].
    pub fn get(&self, name: &str) -> Option<&str> {
        self.form
            .position(name)
            .map(|index| self.values[index].as_str())
    }

    /// Whether the box `name` is checked. `false` when it is not checked,
    /// and when the form has no [`Kind::Checkbox`] called `name`.
    pub fn checked(&self, name: &str) -> bool {
        self.form.position(name).is_some_and(|index| {
            self.form.fields()[index].kind == Kind::Checkbox && self.values[index] == CHECKBOX_VALUE
        })
    }
}

impl std::fmt::Debug for Checked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut map = f.debug_map();
        for (field, value) in self.form.fields().iter().zip(&self.values) {
            map.entry(
                &field.name,
                &format_args!("<{} chars>", value.chars().count()),
            );
        }
        map.finish()
    }
}
