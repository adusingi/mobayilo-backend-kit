//! What a product can say about the command of one tool.

use cli_base::{Layout, View};
use serde_json::Value;

/// Makes the text for people from the data of the server. Every text in the
/// data is already one line of plain text.
pub type ViewFn = fn(&Value, &Layout) -> View;

/// More information about the command of one tool: plain data, and only the
/// name of the tool is required.
///
/// ```
/// use agent_cli::{Paging, ToolCommand};
///
/// const COMMANDS: &[ToolCommand] = &[
///     ToolCommand::new("list_items")
///         .words("items list")
///         .columns(&["id", "title"])
///         .paging(Paging::Next { input: "cursor", output: "next_cursor" }),
///     ToolCommand::new("get_item").words("items get").positional(&["id"]),
/// ];
/// # assert_eq!(COMMANDS.len(), 2);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ToolCommand {
    pub(crate) tool: &'static str,
    pub(crate) words: Option<&'static str>,
    pub(crate) positional: &'static [&'static str],
    pub(crate) rename: &'static [(&'static str, &'static str)],
    pub(crate) clear: &'static [&'static str],
    pub(crate) columns: &'static [&'static str],
    pub(crate) paging: Option<Paging>,
    pub(crate) examples: &'static [&'static str],
    pub(crate) view: Option<ViewFn>,
    pub(crate) question: Option<&'static str>,
}

impl ToolCommand {
    /// The command of the tool with this name, with the default for all the
    /// rest.
    #[must_use]
    pub const fn new(tool: &'static str) -> Self {
        Self {
            tool,
            words: None,
            positional: &[],
            rename: &[],
            clear: &[],
            columns: &[],
            paging: None,
            examples: &[],
            view: None,
            question: None,
        }
    }

    /// The words of the command, for example `items list`. Default: the name
    /// of the tool with dashes, `list-items`. Give the first word its line in
    /// the help with [`Program::group`](cli_base::Program::group).
    #[must_use]
    pub const fn words(mut self, words: &'static str) -> Self {
        self.words = Some(words);
        self
    }

    /// The input fields that are given without a flag, in this order.
    /// Default: none. Best is one field, the thing itself.
    #[must_use]
    pub const fn positional(mut self, fields: &'static [&'static str]) -> Self {
        self.positional = fields;
        self
    }

    /// Other names for input fields on the command line: the field, then its
    /// name. Default: the field with dashes, `due_date` is `--due-date`.
    #[must_use]
    pub const fn rename(mut self, names: &'static [(&'static str, &'static str)]) -> Self {
        self.rename = names;
        self
    }

    /// The input fields that have a `--clear-<name>` flag. It sends `null`,
    /// or an empty list for a list. A list, and a field that can be `null`,
    /// always has this flag when the tool requires it.
    #[must_use]
    pub const fn clear(mut self, fields: &'static [&'static str]) -> Self {
        self.clear = fields;
        self
    }

    /// The columns of the table when the answer is a list. A dot goes inside
    /// an object: `owner.name`. Default: every field that is not an object.
    #[must_use]
    pub const fn columns(mut self, fields: &'static [&'static str]) -> Self {
        self.columns = fields;
        self
    }

    /// How to ask for the next page. Default: no next page.
    #[must_use]
    pub const fn paging(mut self, paging: Paging) -> Self {
        self.paging = Some(paging);
        self
    }

    /// Whole command lines for the help. The first one is also the hint when
    /// an argument is missing. Default: one, made from the example of the tool.
    #[must_use]
    pub const fn examples(mut self, lines: &'static [&'static str]) -> Self {
        self.examples = lines;
        self
    }

    /// The text for people. Default: a list is a table, an object is one
    /// `name: value` line for each field.
    #[must_use]
    pub const fn view(mut self, view: ViewFn) -> Self {
        self.view = Some(view);
        self
    }

    /// The question before a call that can remove or overwrite data.
    /// `{field}` is the value of an input field: `Delete the item {id}?`.
    /// Default: the title of the tool and the whole command.
    #[must_use]
    pub const fn question(mut self, question: &'static str) -> Self {
        self.question = Some(question);
        self
    }
}

/// How a tool gives its next page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paging {
    /// The answer holds the value for the next page (a cursor or a number).
    /// No value, `null` or an empty text: this is the last page.
    Next {
        /// The input field that takes the value.
        input: &'static str,
        /// The field of the answer that holds it.
        output: &'static str,
    },
    /// The input says how many records to leave out.
    Offset {
        /// The input field with the number of records to leave out.
        input: &'static str,
        /// The field of the answer with the number of all records.
        total: &'static str,
    },
}

impl Paging {
    /// The input field.
    pub(crate) const fn input(self) -> &'static str {
        match self {
            Self::Next { input, .. } | Self::Offset { input, .. } => input,
        }
    }

    /// The field of the answer.
    pub(crate) const fn output(self) -> &'static str {
        match self {
            Self::Next { output, .. } => output,
            Self::Offset { total, .. } => total,
        }
    }
}
