//! A program: its commands, and one run of it.

use std::ffi::OsString;
use std::process::ExitCode;
use std::rc::Rc;

use clap::{Arg, ArgAction, ArgMatches, Command};

use crate::app::App;
use crate::builtin;
use crate::entry::{Action, Entry};
use crate::error::{CliError, Exit};
use crate::machine::Machine;
use crate::output::{Output, Style};
use crate::session::Session;
use crate::{help, usage};

/// The flags that every command has. A command has no flag of its own with
/// one of these names.
pub const GLOBAL_FLAGS: [&str; 6] = ["json", "quiet", "no-color", "no-input", "server", "debug"];

/// The widest line of the help.
const HELP_WIDTH: usize = 100;

/// A whole command line program.
///
/// It already has the commands `login`, `logout`, `status`, `doctor`,
/// `commands` and `completion`, and the flags of [`GLOBAL_FLAGS`].
pub struct Program {
    app: App,
    groups: Vec<(String, String)>,
    entries: Vec<Entry>,
    builtins: Vec<Entry>,
}

impl Program {
    /// A program with only the commands that every program has.
    #[must_use]
    pub fn new(app: App) -> Self {
        Self {
            app,
            groups: Vec::new(),
            entries: Vec::new(),
            builtins: builtin::entries(&app),
        }
    }

    /// Gives a group of commands its line in the help, for example `sites`
    /// for the commands `sites list` and `sites add`.
    #[must_use]
    pub fn group(mut self, words: impl Into<String>, about: impl Into<String>) -> Self {
        self.groups.push((words.into(), about.into()));
        self
    }

    /// Adds a command. The help shows the commands in the order in which they
    /// were added, so the most common one comes first.
    #[must_use]
    pub fn command(mut self, entry: Entry) -> Self {
        self.entries.push(entry);
        self
    }

    /// The data of the program.
    #[must_use]
    pub const fn app(&self) -> &App {
        &self.app
    }

    /// Every command, with the built-in ones at the end.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> + Clone {
        self.entries.iter().chain(&self.builtins)
    }

    /// Runs the program for this process.
    #[must_use]
    pub fn main(&self) -> ExitCode {
        ExitCode::from(self.run(std::env::args_os(), Machine::real(self.app.name)))
    }

    /// Runs the program one time and returns its exit code. The first of
    /// `args` is the name of the program.
    ///
    /// Do not call it inside an async runtime: the HTTP client blocks.
    pub fn run<T: Into<OsString>>(
        &self,
        args: impl IntoIterator<Item = T>,
        machine: Machine,
    ) -> u8 {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let machine = Rc::new(machine);
        // The command line can be wrong, and its error also needs the style.
        let given = |flag: &str| args.iter().take_while(|a| *a != "--").any(|a| a == flag);
        let style = Style {
            json: given("--json"),
            quiet: given("--quiet"),
            no_color: given("--no-color"),
            debug: given("--debug"),
        };
        let output = Rc::new(Output::new(&self.app, Rc::clone(&machine), style));
        let exit = match self.execute(&args, &machine, &output) {
            Ok(()) => Exit::Success,
            Err(error) => {
                output.error(&error);
                error.exit
            }
        };
        if exit == Exit::Success && output.lost_a_message() {
            return Exit::Local.code();
        }
        exit.code()
    }

    fn execute(
        &self,
        args: &[OsString],
        machine: &Rc<Machine>,
        output: &Rc<Output>,
    ) -> Result<(), CliError> {
        let width = machine.stdout.width.unwrap_or(HELP_WIDTH).min(HELP_WIDTH);
        let mut command = self.clap().term_width(width);
        let matches = match command.try_get_matches_from_mut(args) {
            Ok(matches) => matches,
            Err(error) if usage::is_help(&error) => return output.help(&error.render()),
            Err(error) => return Err(usage::explain(self, &command, args, &error)),
        };
        let (words, matches) = leaf(&matches);
        let entry = self
            .entries()
            .find(|entry| entry.words() == words)
            .ok_or_else(|| CliError::usage(format!("There is no command {}", words.join(" "))))?;
        match entry.action() {
            Action::Describe => builtin::commands::describe(self, output),
            Action::Complete => builtin::completion::print(self, matches, output),
            Action::Run(run) => {
                let server = matches.get_one::<String>("server").map(String::as_str);
                let no_input = matches.get_flag("no-input");
                Session::new(
                    self.app,
                    Rc::clone(machine),
                    Rc::clone(output),
                    server,
                    no_input,
                )
                .and_then(|session| run(&session, matches))
            }
        }
        // Every error says what to do next, also one of the server.
        .map_err(|e| e.or_hint(|| format!("See: {} {} --help", self.app.name, words.join(" "))))
    }

    /// The `clap` command of the whole program.
    pub(crate) fn clap(&self) -> Command {
        let entries: Vec<&Entry> = self.entries().collect();
        let root = Command::new(self.app.name)
            .bin_name(self.app.name)
            .version(self.app.version)
            .about(self.app.about)
            .args(global_args(&self.app))
            .after_help(help::short(self))
            .after_long_help(help::long(self));
        self.with_commands(root, &entries, 0)
    }

    /// `command` with the entries that have one more word than `depth`.
    fn with_commands(&self, command: Command, entries: &[&Entry], depth: usize) -> Command {
        let mut command = command
            .subcommand_required(true)
            .arg_required_else_help(true);
        let mut done: Vec<&str> = Vec::new();
        for entry in entries {
            let Some(word) = entry.words().get(depth) else {
                continue;
            };
            if done.contains(&word.as_str()) {
                continue;
            }
            done.push(word);
            if entry.words().len() == depth + 1 {
                command = command.subcommand(entry.clap());
                continue;
            }
            let inside: Vec<&Entry> = entries
                .iter()
                .filter(|e| e.words().get(depth) == Some(word))
                .copied()
                .collect();
            let words = entry.words()[..=depth].join(" ");
            let about = self.groups.iter().find(|(group, _)| *group == words);
            let group = Command::new(word.clone())
                .about(about.map_or_else(String::new, |(_, about)| about.clone()));
            command = command.subcommand(self.with_commands(group, &inside, depth + 1));
        }
        command
    }
}

/// The words of the command that was given, and its own arguments.
fn leaf(matches: &ArgMatches) -> (Vec<String>, &ArgMatches) {
    let mut words = Vec::new();
    let mut matches = matches;
    while let Some((word, inside)) = matches.subcommand() {
        words.push(word.to_owned());
        matches = inside;
    }
    (words, matches)
}

/// The arguments for [`GLOBAL_FLAGS`].
fn global_args(app: &App) -> Vec<Arg> {
    let flag = |name: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .help(help)
            .action(ArgAction::SetTrue)
    };
    let server = Arg::new("server")
        .long("server")
        .value_name("URL")
        .help(format!(
            "Use this server [variable: {}] [default: {}]",
            app.server_variable, app.server
        ));
    [
        flag("json", "Print the data, and errors, as JSON"),
        flag("quiet", "Print no notes, only data and errors"),
        flag("no-color", "Print no colour [also: NO_COLOR=1]"),
        flag("no-input", "Never ask a question"),
        server,
        flag("debug", "Show each call to the server on standard error"),
    ]
    .into_iter()
    .map(|arg| arg.global(true).help_heading("Flags of every command"))
    .collect()
}
