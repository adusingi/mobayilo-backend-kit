//! Errors of the command line: the message of `clap` in our form, with a hint
//! that the person or the agent can use at once.

use std::ffi::OsString;
use std::ops::Range;

use clap::Command;
use clap::error::{ContextKind, ContextValue, Error, ErrorKind};

use crate::app::App;
use crate::error::CliError;
use crate::plain;
use crate::program::Program;
use crate::shell::shell_word;

/// The help or the version, which are data and not errors.
pub(crate) fn is_help(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    )
}

/// `error` as a [`CliError`]. The hint is the whole command with the one word
/// corrected; a missing argument shows the first example of the command.
pub(crate) fn explain(
    program: &Program,
    root: &Command,
    args: &[OsString],
    error: &Error,
) -> CliError {
    let app = program.app();
    let words = words(root, args);
    let command = [&[app.name.to_owned()], &words[..]].concat().join(" ");
    let result = CliError::usage(message(error));
    if let Some((wrong, right)) = suggestion(error) {
        let line = corrected(app, root, args, error, |args, i| {
            replaced(args[i], &wrong, &right).map(|word| (i..i + 1, word))
        });
        return result.hint(match (line, error.kind()) {
            (Some(line), _) => format!("Did you mean: {line}"),
            (None, ErrorKind::InvalidValue) => format!("Did you mean: {right}"),
            (None, _) => format!("Did you mean: {command} {right}"),
        });
    }
    if error.kind() == ErrorKind::UnknownArgument {
        let line = corrected(app, root, args, error, |args, i| {
            let flag = args[i - 1];
            // `--` alone ends the flags.
            let joined = flag.len() > 2 && flag.starts_with("--") && !flag.contains('=');
            joined.then(|| (i - 1..i + 1, format!("{flag}={}", args[i])))
        });
        if let Some(line) = line {
            return result.hint(format!("Use = before this value: {line}"));
        }
    }
    let entry = program.entries().find(|entry| entry.words() == words);
    let example = entry.and_then(|entry| entry.examples().first());
    match (error.kind(), example) {
        (ErrorKind::MissingRequiredArgument, Some(example)) => {
            result.hint(format!("Example: {example}"))
        }
        _ => result.hint(format!("See: {command} --help")),
    }
}

/// The wrong word and the one that `clap` suggests.
fn suggestion(error: &Error) -> Option<(String, String)> {
    let pairs = [
        (
            ContextKind::InvalidSubcommand,
            ContextKind::SuggestedSubcommand,
        ),
        (ContextKind::InvalidArg, ContextKind::SuggestedArg),
        (ContextKind::InvalidValue, ContextKind::SuggestedValue),
    ];
    let first = |kind| context(error, kind).into_iter().next();
    pairs
        .into_iter()
        .find_map(|(wrong, right)| Some((first(wrong)?, first(right)?)))
}

/// `arg` with `right` in the place of `wrong`: the whole argument, or one side
/// of `--flag=value`.
fn replaced(arg: &str, wrong: &str, right: &str) -> Option<String> {
    if arg == wrong {
        return Some(right.to_owned());
    }
    match arg.split_once('=')? {
        (flag, value) if flag == wrong => Some(format!("{right}={value}")),
        (flag, value) if value == wrong && flag.starts_with("--") => {
            Some(format!("{flag}={right}"))
        }
        _ => None,
    }
}

/// The command line of the person with one change. `change` gives the
/// arguments to take away and the new one, for the argument at a place. The
/// first change that the parser agrees with counts: the wrong word can also be
/// the value of another flag.
fn corrected(
    app: &App,
    root: &Command,
    args: &[OsString],
    error: &Error,
    change: impl Fn(&[&str], usize) -> Option<(Range<usize>, String)>,
) -> Option<String> {
    let args: Option<Vec<&str>> = args.iter().map(|arg| arg.to_str()).collect();
    let args = args?;
    let args = (1..args.len()).find_map(|i| {
        let (place, word) = change(&args, i)?;
        let mut new: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        new.splice(place, [word]);
        is_better(root, &new, error).then_some(new)
    })?;
    let words = args.windows(2).map(|pair| shown(&pair[0], &pair[1]));
    let words: Option<Vec<String>> = words.collect();
    Some(format!("{} {}", app.name, words?.join(" ")))
}

/// The parser takes `args`, or has another problem, and not with a value.
fn is_better(root: &Command, args: &[String], old: &Error) -> bool {
    let Err(new) = root.clone().try_get_matches_from(args) else {
        return true;
    };
    let about = |error: &Error| {
        let kinds = [
            ContextKind::InvalidArg,
            ContextKind::InvalidSubcommand,
            ContextKind::InvalidValue,
        ];
        kinds.map(|kind| context(error, kind))
    };
    let bad_value = matches!(
        new.kind(),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation | ErrorKind::TooManyValues
    );
    !bad_value && about(&new) != about(old)
}

/// An argument of the person, which comes after `before`, as a part of a
/// command to copy. `None`: it cannot be written, or it can hold a password:
/// an address with an `@`, and for `--server` also without `https://`. A token
/// in it is masked with the whole error
/// ([`Output::error`](crate::Output::error)).
fn shown(before: &str, arg: &str) -> Option<String> {
    let address = before == "--server" || arg.starts_with("--server=") || arg.contains("://");
    if plain::line(arg) != arg || (address && arg.contains('@')) {
        return None;
    }
    match arg.split_once('=') {
        Some((flag, value)) if flag.starts_with("--") => {
            Some(format!("{}={}", shell_word(flag)?, shell_word(value)?))
        }
        _ => shell_word(arg),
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

/// The words of the command in `args`, as far as they are correct. A flag, and
/// the value of `--server`, can stand before a word.
fn words(root: &Command, args: &[OsString]) -> Vec<String> {
    let mut words = Vec::new();
    let mut command = root;
    let mut args = args.iter().skip(1).filter_map(|arg| arg.to_str());
    while let Some(arg) = args.next() {
        if arg == "--server" {
            args.next();
        } else if let Some(inside) = command.find_subcommand(arg) {
            words.push(arg.to_owned());
            command = inside;
        } else if !arg.starts_with('-') {
            break;
        }
    }
    words
}
