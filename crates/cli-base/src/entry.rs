//! One command: its words, its help, its arguments and its function.

use clap::{Arg, ArgMatches, Command};

use crate::error::CliError;
use crate::session::Session;

/// The function of a command.
type Handler = Box<dyn Fn(&Session, &ArgMatches) -> Result<(), CliError>>;

/// What runs when the person gives the command.
pub(crate) enum Action {
    /// A function that works with the session.
    Run(Handler),
    /// `commands`: needs the program itself and no server.
    Describe,
    /// `completion`: needs the program itself and no server.
    Complete,
}

/// One command of a [`Program`](crate::Program).
pub struct Entry {
    words: Vec<String>,
    about: String,
    details: String,
    args: Vec<Arg>,
    examples: Vec<String>,
    action: Action,
}

impl Entry {
    /// A command. `words` are its words with one space between them, for
    /// example `upload` or `sites list`. `about` is one line: a capital
    /// letter, no period at the end.
    pub fn new(
        words: impl AsRef<str>,
        about: impl Into<String>,
        run: impl Fn(&Session, &ArgMatches) -> Result<(), CliError> + 'static,
    ) -> Self {
        Self::with_action(words.as_ref(), about.into(), Action::Run(Box::new(run)))
    }

    pub(crate) fn with_action(words: &str, about: String, action: Action) -> Self {
        Self {
            words: words.split_whitespace().map(str::to_owned).collect(),
            about,
            details: String::new(),
            args: Vec::new(),
            examples: Vec::new(),
            action,
        }
    }

    /// More text for `--help` of this command.
    #[must_use]
    pub fn details(mut self, details: impl Into<String>) -> Self {
        self.details = details.into();
        self
    }

    /// Adds an argument or a flag. Never one for a secret, and never one with
    /// a name of [`GLOBAL_FLAGS`](crate::GLOBAL_FLAGS).
    #[must_use]
    pub fn arg(mut self, arg: Arg) -> Self {
        self.args.push(arg);
        self
    }

    /// Adds an example: a whole command line that works, for example
    /// `files sites list --json`. The first one is also the hint when an
    /// argument is missing. Each command has at least one.
    #[must_use]
    pub fn example(mut self, example: impl Into<String>) -> Self {
        self.examples.push(example.into());
        self
    }

    /// The words of the command.
    #[must_use]
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// The examples.
    #[must_use]
    pub fn examples(&self) -> &[String] {
        &self.examples
    }

    pub(crate) fn about(&self) -> &str {
        &self.about
    }

    pub(crate) fn details_text(&self) -> &str {
        &self.details
    }

    pub(crate) const fn action(&self) -> &Action {
        &self.action
    }

    /// The `clap` command of the last word.
    pub(crate) fn clap(&self) -> Command {
        let name = self.words.last().cloned().unwrap_or_default();
        let mut command = Command::new(name)
            .about(self.about.clone())
            .args(self.args.clone());
        if !self.details.is_empty() {
            command = command.long_about(format!("{}\n\n{}", self.about, self.details));
        }
        if !self.examples.is_empty() {
            command = command.after_help(format!("Examples:\n  {}", self.examples.join("\n  ")));
        }
        command
    }
}
