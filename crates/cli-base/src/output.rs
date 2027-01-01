//! Where data and messages go, and in which form.
//!
//! Data goes to standard output, all the rest to standard error.

use std::rc::Rc;

use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::app::App;
use crate::error::CliError;
use crate::machine::{Machine, Stream};
use crate::{plain, token};

/// The flags that change the output.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Style {
    pub json: bool,
    pub quiet: bool,
    pub no_color: bool,
    pub debug: bool,
}

/// The space that a view has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// The columns of the terminal. `None`: the output does not go to a
    /// terminal, so no text may be cut.
    pub width: Option<usize>,
}

/// What a person sees of an answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// The data, for standard output. Empty: nothing is printed.
    pub text: String,
    /// Totals, the next page, the next command: for standard error.
    pub notes: Vec<String>,
}

impl View {
    /// A view with this text and no notes.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            notes: Vec::new(),
        }
    }

    /// Adds a note.
    #[must_use]
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

/// The two outputs of a program.
pub struct Output {
    machine: Rc<Machine>,
    prefix: &'static str,
    style: Style,
}

impl Output {
    pub(crate) fn new(app: &App, machine: Rc<Machine>, style: Style) -> Self {
        Self {
            machine,
            prefix: app.token_prefix,
            style,
        }
    }

    /// True with `--json`.
    #[must_use]
    pub const fn is_json(&self) -> bool {
        self.style.json
    }

    /// Prints the data of the server.
    ///
    /// With `--json` it is the data as it came; only characters that can
    /// change a terminal are written as `\uXXXX`, which is the same value.
    /// Otherwise `view` makes the text from a copy of the data in which every
    /// text is already one line of plain text ([`plain::value`]).
    ///
    /// # Errors
    /// `output_error` when the output cannot be written, for example on a
    /// full disk. A closed pipe is not an error. `unreadable_answer` when the
    /// data has a number or a depth that only `--json` can print. Both are
    /// exit 1: the call itself was good.
    pub fn print(
        &self,
        raw: &RawValue,
        view: impl FnOnce(&Value, &Layout) -> View,
    ) -> Result<(), CliError> {
        if self.style.json {
            return self.data(&plain::json(raw.get()));
        }
        let value: Value = serde_json::from_str(raw.get()).map_err(|e| {
            let message = format!("The call is done, but its answer cannot be shown: {e}");
            CliError::local("unreadable_answer", message).hint(
                "If this command changes something, do not run it again. If it only reads, add \
                 --json",
            )
        })?;
        let layout = Layout {
            width: self.machine.stdout.width,
        };
        let view = view(&plain::value(&value), &layout);
        if !view.text.is_empty() {
            self.data(&plain::lines(&view.text))?;
        }
        view.notes.iter().for_each(|note| self.note(note));
        Ok(())
    }

    /// Prints data that the program made itself: `json` with `--json`, else
    /// `text`. A text of other people inside `text` goes through
    /// [`plain::line`] first, so that it cannot add a line.
    ///
    /// # Errors
    /// As [`print`](Self::print).
    pub fn value(&self, json: &Value, text: &str) -> Result<(), CliError> {
        if self.style.json {
            self.data(&plain::json(&json.to_string()))
        } else {
            self.data(&plain::lines(text))
        }
    }

    /// Prints one line for a person on standard error. Nothing with `--json`
    /// or `--quiet`.
    pub fn note(&self, text: &str) {
        if !self.style.json && !self.style.quiet {
            self.message(&plain::line(text));
        }
    }

    /// Prints an error on standard error: two lines, the hint last, or one
    /// line of JSON with `--json`. Its texts are plain in both forms, a long
    /// one is cut, and a token in them is masked.
    pub fn error(&self, error: &CliError) {
        let error = error.clone().safe(self.prefix);
        if self.style.json {
            self.message(&plain::json(&json!({ "error": error }).to_string()));
            return;
        }
        let word = if self.color(&self.machine.stderr) {
            "\x1b[1;31merror:\x1b[0m"
        } else {
            "error:"
        };
        self.message(&format!("{word} {}", error));
        if let Some(hint) = &error.hint {
            self.message(hint);
        }
    }

    /// Prints a detail of a call with `--debug`. A token in it is masked.
    pub(crate) fn debug(&self, text: &str) {
        if !self.style.debug {
            return;
        }
        let text = token::safe(text, self.prefix);
        if self.style.json {
            self.message(&plain::json(&json!({ "debug": text }).to_string()));
        } else {
            self.message(&format!("debug: {text}"));
        }
    }

    /// Shows `text` in the terminal until the result is dropped.
    pub(crate) fn working(&self, text: &str) -> Working<'_> {
        let stream = &self.machine.stderr;
        let style = self.style;
        let shown = stream.terminal
            && !(style.json || style.quiet || style.debug)
            && self.machine.variable("TERM").as_deref() != Some("dumb");
        if shown {
            let _ = stream.write(&plain::line(text));
        }
        Working(shown.then_some(stream))
    }

    /// Prints the text of the program itself (help, a completion script).
    pub(crate) fn own_text(&self, text: &str) -> Result<(), CliError> {
        self.data(text)
    }

    /// The help and the version, with colour when the terminal has it.
    pub(crate) fn help(&self, help: &clap::builder::StyledStr) -> Result<(), CliError> {
        if self.color(&self.machine.stdout) {
            self.data(&help.ansi().to_string())
        } else {
            self.data(&help.to_string())
        }
    }

    /// True when a message could not be written.
    pub(crate) fn lost_a_message(&self) -> bool {
        self.machine.stderr.failed()
    }

    fn color(&self, stream: &Stream) -> bool {
        stream.terminal
            && !self.style.json
            && !self.style.no_color
            && self.machine.variable("NO_COLOR").is_none()
            && self.machine.variable("TERM").as_deref() != Some("dumb")
    }

    fn data(&self, text: &str) -> Result<(), CliError> {
        let text = format!("{}\n", text.trim_end_matches('\n'));
        self.machine.stdout.write(&text).map_err(|e| {
            CliError::local("output_error", format!("Cannot write the output: {e}"))
                .hint("The command itself can be done. Check the disk before you run it again")
        })
    }

    /// One line on standard error. When that fails there is no place left for
    /// a message, so the program only ends with exit code 1.
    fn message(&self, line: &str) {
        let _ = self.machine.stderr.write(&format!("{line}\n"));
    }
}

/// A line such as "Calling files.example.com..." that goes away when this is
/// dropped.
pub(crate) struct Working<'a>(Option<&'a Stream>);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        if let Some(stream) = self.0 {
            let _ = stream.write("\r\x1b[2K");
        }
    }
}
