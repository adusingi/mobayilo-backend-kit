//! Errors of the command line: the message of `clap` in our form, with a hint
//! that the person or the agent can use at once.

use std::ffi::OsString;

use clap::Command;
use clap::error::{ContextKind, ContextValue, Error, ErrorKind};

use crate::error::CliError;
use crate::program::Program;

/// The help or the version, which are data and not errors.
pub(crate) fn is_help(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    )
}

/// `error` as a [`CliError`]. The suggestion of `clap` is the hint; a missing
/// argument shows the first example of the command.
pub(crate) fn explain(
    program: &Program,
    root: &Command,
    args: &[OsString],
    error: &Error,
) -> CliError {
    let words = words(root, args);
    let mut command = program.app().name.to_owned();
    for word in &words {
        command.push(' ');
        command.push_str(word);
    }
    let suggestion = |kind| context(error, kind).into_iter().next();
    let example = program
        .entries()
        .find(|entry| entry.words() == words)
        .and_then(|entry| entry.examples().first());

    if let Some(word) = suggestion(ContextKind::SuggestedSubcommand)
        .or_else(|| suggestion(ContextKind::SuggestedArg))
    {
        return CliError::usage(message(error)).hint(format!("Did you mean: {command} {word}"));
    }
    if let Some(value) = suggestion(ContextKind::SuggestedValue) {
        return CliError::usage(message(error)).hint(format!("Did you mean: {value}"));
    }
    match (error.kind(), example) {
        (ErrorKind::MissingRequiredArgument, Some(example)) => {
            CliError::usage(message(error)).hint(format!("Example: {example}"))
        }
        _ => CliError::usage(message(error)).hint(format!("See: {command} --help")),
    }
}

/// What is wrong, on one line.
fn message(error: &Error) -> String {
    if error.kind() == ErrorKind::MissingRequiredArgument {
        let missing = context(error, ContextKind::InvalidArg);
        if !missing.is_empty() {
            return format!("Missing: {}", missing.join(", "));
        }
    }
    let text = error.render().to_string();
    let text = text.trim_start_matches("error: ");
    // The usage and the tips come after the first empty line.
    let what: Vec<&str> = text
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .map(str::trim)
        .collect();
    let mut what = what.join(" ");
    if let Some(first) = what.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    what
}

/// The texts of one kind of context.
fn context(error: &Error, kind: ContextKind) -> Vec<String> {
    match error.get(kind) {
        Some(ContextValue::String(text)) => vec![text.clone()],
        Some(ContextValue::Strings(texts)) => texts.clone(),
        _ => Vec::new(),
    }
}

/// The words of the command in `args`, as far as they are correct.
fn words(root: &Command, args: &[OsString]) -> Vec<String> {
    let mut words = Vec::new();
    let mut command = root;
    for arg in args.iter().skip(1).filter_map(|arg| arg.to_str()) {
        if let Some(inside) = command.find_subcommand(arg) {
            words.push(arg.to_owned());
            command = inside;
        }
    }
    words
}
